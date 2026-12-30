# Developing DCP-Rust

This document describes the architecture, repository layout, build and test
workflow, examples, public fixtures, CI and release process for the Rust port.

## Architecture

DCP-Rust is a small, dependency-light Rust library built around the same three
ideas as DCP-Java:

1. **Everything is a bit stream.** Primitives implement
   `BitStreamSerializable`; codecs implement `BitStreamCodec<H>`; neither
   requires materializing a `Vec<u8>` for the whole payload.
2. **One streaming contract for codecs.** `encode_to` receives both the output
   stream and input stream; `decode_from` receives input and output streams.
   The hint carries only the framing information a codec needs.
3. **Readable implementations.** Shared helpers keep bit conventions and
   validation consistent: `BitUtil` owns single-field fixed-width bit I/O,
   `BitStreamCodecSupport` owns codec-facing primitive, byte, double, framed
   and multi-value fixed-width packing helpers, `ArithmeticCodingEngine` /
   `AdaptiveFrequencyModel` own entropy coding models, and
   `PrefixCodecSupport` / `CanonicalHuffman` own prefix-code construction.

The crate is `#![forbid(unsafe_code)]` and has only two runtime dependencies:
`num-bigint` and `num-traits` for arbitrary-precision integer primitives.

### Layer map

```text
dcp::io
  BitInputStream / BitOutputStream         bit and byte access, flush, metrics
  impls::ByteArrayBit*Stream              in-memory streams
  impls::ChannelBit*Stream                 buffered Read/Write-backed streams
  impls::MockBit*Stream                    test string-backed streams

dcp::entities
  primitives/                              variable-length and fixed-width integers
  array/ object/                           structured serializers
  bit/                                     Bit, BitBuffer, BitStreamCodec<H>, BitStreamCodecSupport,
                                           BufferingBitStreamCodec, ProgressiveHint, SeekableChunkCodec
  codes/statistical/                       byte-stream and entropy codecs
  codes/dictionary/                        dictionary, LZ, columnar, transport, symbol and bitmap codecs
  transform/                               BitStreamTransform<H>, ChainedBitStreamCodec<H>,
                                           TransformGraphCodec<H>
  graphics/                                Morton3D, smallest-three quaternions, octahedral normals,
                                           splats, meshes, textures and transforms
  video/                                   temporal latent conditioning, refresh blending, film grain
  audio/                                   normalized factorized and semantic audio RVQ helpers
  radio/                                   FT8 CRC/LDPC framing, APRS Base-91 and fountain primitives
  integrity/                               configurable Crc and Sha256 helpers
  entropy/                                 shared arithmetic engine, frequency models, latent models
  symbol/                                  Symbol, SymbolMultiton, SymbolSequenceCodec,
                                           Trie<T>, StringTrie, Morse/Varicode/Smaz/VariableName codecs
  lossy/                                   quantization, tensor-train packing, sketches and dimensionality samplers
  signal/                                  FFT, DCT, DWT (Haar/5-3/9-7 lifting), MDCT, Hadamard math
  specialized/                             motion prediction, predictive filters, time-series/deltas, rolling hash/CDC,
                                           perceptual weights, color/sample helpers
  succinct/                                rank/select bit vectors, wavelet trees and compressed queries
```

The Java `codes/` package is split into two Rust submodules (`statistical` and
`dictionary`) purely for maintainability; both are re-exported from
`dcp::entities::codes`, so every type keeps the same public path
(`dcp::entities::codes::HuffmanCodec`, `...::RoaringBitmap`, etc.).

### Placement and simplicity rules

- All classes that encode or decode a sequence to/from bit streams belong in
  `codes/`. Composable/container abstractions remain in `transform/` and
  `bit/`; integrity helpers live in `integrity/`.
- `BitUtil` contains only primitive fixed-width bit/byte operations on a single
  field. Framed writing, headers and multi-value loops live in
  `BitStreamCodecSupport` or in the owning codec.
- Do not add methods to the `BitStreamCodec` trait; keep it to
  `encode_to` / `decode_from`.
- Prefer shared constants and named protocol/algorithm values over unexplained
  literals. No `unsafe`.
- Prefer composition of existing helpers over parallel implementations.
  Deterministic seeded mixing lives in `Mix64Util`; compare reconstructed media
  with `ExampleMetrics` in the examples crate.
- Byte codec length hints are `Option<i64>`, mirroring Java `Long`:
  `Some(n)` is a non-negative byte count, `None` is null/absent for
  self-describing formats. Do not introduce `usize`/`i32` length hints at codec
  boundaries; validate `i32::MAX` only at `BitStreamCodecSupport::checked_int_length`.
- No implicit 32-bit length header is written by a codec. Callers that need
  length framing provide it in their own container or hint.
- Some encode paths are two-pass and buffer the hinted input for frequency
  tables or match finding. Those codecs implement the marker trait
  `BufferingBitStreamCodec`. Decode paths stream output.

### Rust API conventions

The port is intentionally close to the Java reference; the systematic
adaptations are:

| Java | Rust |
|---|---|
| checked exceptions / `IllegalArgumentException` | `Result<T>`, `DcpError::{InvalidArgument, IndexOutOfBounds, InvalidState, Io}` |
| `new Foo(...)` validating constructor | `Foo::new(...) -> Result<Foo>` |
| `new Foo(size).readFrom(stream)` | `Foo::with_size(size)?.read_from(&mut stream)?` (instance method from `BitStreamSerializable`) |
| `Long` hint (nullable) | `Option<i64>` |
| `int` / `long` | `i32` / `i64` (unsigned non-negative Java values stay `i64` for wire parity) |
| `byte[]` | `Vec<u8>` / `&[u8]` |
| overloaded methods | distinct snake_case names (`*_with_hint`, `reconstruct_with_hint`, etc.) |
| nested class `Outer.Inner` | sibling module/type re-exported at the package root (and often aliased as `OuterInner`) |
| Java `Iterator` / `Iterable` | Rust `Iterator` / `Vec` / slices |
| `java.math.BigInteger` | `num_bigint::BigInt` |
| `java.math.BigDecimal` | `DecimalNumber` + `BigDecimal` primitive |

`BitStreamSerializable` is an instance-based trait, mirroring Java's
`new X().readFrom(...)` pattern:

```rust
pub trait BitStreamSerializable: Sized {
    fn read_from(&self, input: &mut dyn BitInputStream) -> Result<Self>;
    fn write_to(&self, output: &mut dyn BitOutputStream) -> Result<()>;
}
```

`BitStreamCodec<H>` is stateless (`&self`) like the Java codecs:

```rust
pub trait BitStreamCodec<H> {
    fn encode_to(&self, output: &mut dyn BitOutputStream,
                 input: &mut dyn BitInputStream, hint: H) -> Result<()>;
    fn decode_from(&self, input: &mut dyn BitInputStream,
                   output: &mut dyn BitOutputStream, hint: H) -> Result<()>;
}
```

### Designing primitives: hints, constants and iteration

- Use an immutable hint when a decoder needs out-of-band context that the
  payload does not carry, or when a caller wants progressive/streaming limits.
  Validate every hint constructor; keep every accessor side-effect free.
- Current hint patterns: `SeekableChunkCodec::Hint` (total length, chunk size),
  `SharedDictionaryHint` (defensive dictionary copy + content length),
  `TokenArithmeticHint` (immutable caller-supplied distributions),
  `ProgressiveHint` (logical unit count, optional max bits, quality layer),
  `XorFountainCodec::Hint` + `StreamCodec` (block size, original length, symbol
  count, seed).
- Keep algorithm/configuration parameters explicit when they are part of the
  API object rather than stream framing (for example `SinusoidalVocoder` sample
  rate and sinusoid count, `GaussianSplatLod` cluster size, fixed FT8/APRS
  protocol constants).
- Module constants belong in `entities::constants`; protocol/algorithm values
  stay as named constants in the owning module and are promoted only when
  callers need them.

### Bit streams and metrics

`BitInputStream` and `BitOutputStream` expose bit operations (`read_bit`,
`write_bit`, `read_byte`, `write_byte`, `read_bytes`, `write_bytes`) plus
`flush_bits`. `BitOutputStream::flush_bits` pads a partial byte with zeros.
`BitStreamMetrics` counts bits/bytes read and written plus flushes; the bytes
array and channel-backed streams use aligned byte fast paths and report those
through the same counters. Codecs depend only on the traits, never on concrete
stream types.

### Codec hint contract

Byte codecs use `BitStreamCodec<Option<i64>>`:

- `encode_to(..., hint)` reads exactly the hinted input bytes and writes the
  codec payload.
- `decode_from(..., hint)` produces exactly the hinted decoded bytes when the
  format does not carry its own length; self-describing formats may validate
  the hint or ignore `None`.
- `BitStreamCodecSupport::checked_int_length(hint, "CodecName")?` validates the
  non-negative/int-range hint before allocation.
- Empty, single-symbol, all-byte-value, malformed-input and truncated-input
  cases are covered by tests where applicable.

### Composable foundations and integrity

- `BitStreamTransform<H>` defines invertible `forward` / `inverse` bit-stream
  stages. Stages are domain-neutral, stateless/thread-safe and take framing
  through the hint.
- `ChainedBitStreamCodec<H>` applies transform stages in order before a
  terminal codec and reverses them after decoding.
- `ProgressiveHint` is an immutable logical-unit count with optional
  `max_bits_to_read` and `max_quality_layer` limits.
- `SeekableChunkCodec` wraps any byte codec in a self-describing container with
  header, chunk offset table and independently decodable chunks; sequential
  encode/decode and `decode_chunk` random access are ported (the Java parallel
  `ExecutorService` overloads are intentionally omitted).
- `Crc` is an immutable configurable CRC (widths 1-32, optional reflection and
  initial/final XOR, `crc32()` and `ft8()` presets). `Sha256` provides array,
  streaming and constant-time comparison helpers without external crates.
- `TransformGraphCodec` writes the same self-describing `DGPH` single-path
  transform DAG header and rejects malformed/disconnected graphs.

### Domain packages

- `signal`: FFT, 1D/2D DCT, DWT lifting (Haar/5-3/9-7 float and integer),
  MDCT direct + FFT fast path, Hadamard.
- `lossy`: scalar/vector/group-wise quantizers, banding/clustering/differential
  and range transformers, Bloom/HyperLogLog, sketches, tensor-train packing,
  KV-cache delta, Matryoshka RVQ, top-k sparse update, orthogonal block floats.
- `specialized`: prediction/filters, quadtree/intra/motion, loop filter,
  time-series delta/XOR, rolling hash/CDC, keyframe decimation, perceptual
  weights, color conversion, wave generation, shape binning, symplectic
  integration, event-camera quadtree, XOR rollback deltas.
- `graphics`: Morton3D, quaternion/octahedral packing and transforms, splat LOD
  and attribute atlas, meshlet pages, texture blocks, mutable mip deltas, pose
  deformation, quaternion splines, blendshape masks, motion matching, SH probes.
- `video`: `LatentTemporalConditioner` and `FilmGrainSideChannel`.
- `audio`: `FactorizedRvq`, `SemanticAudioRvq` (with `ProgressiveHint` layers),
  `SinusoidalVocoder`.
- `radio`: `AprsBase91`, `Ft8CrcFrame`, `Ft8Ldpc`, `XorFountainCodec` with
  `Hint`, `Decoder` and `StreamCodec`.
- `succinct`: rank/select bit vectors, wavelet trees, compressed queries.

## Repository layout

| Path | Purpose |
|---|---|
| `src/` | Library (`dcp-rust` package, lib name `dcp`) |
| `tests/` | Integration and parity tests for primitives, codecs, domains, examples-side helpers |
| `examples/` | Workspace member `dcp-rust-examples`: runnable examples, fixtures and fixture-backed tests |
| `examples/resources/public/` | Public dataset fixtures with attribution |
| `IMPLEMENTATIONS.md` | Primitive/codec/example implementation table with Rust source links |
| `README.md` | User-facing overview and consumption instructions |
| `DEVELOP.md` | This document |
| `.github/workflows/ci.yml` | CI matrix, tests, docs and lint checks |
| `.github/workflows/release.yml` | Tag-driven crates.io publish and GitHub release |

## Build and test

Requirements: Rust 1.70+ (MSRV) and Cargo. The current toolchain used for
validation is Rust 1.96.

```sh
cargo test --workspace                 # library + examples tests
cargo build --release --workspace      # optimized library and examples crate
cargo doc --no-deps -p dcp-rust        # rustdoc
cargo fmt --all -- --check             # formatting check
cargo clippy --workspace --all-targets # lints
```

The examples crate is a normal workspace member. `cargo test --workspace`
runs all library tests, parity tests and fixture-backed example tests.

## Examples

The `dcp-rust-examples` crate mirrors the DCP-Java examples artifact. See
[`examples/README.md`](examples/README.md) for the inventory and scope notes.
Highlights:

- **DNA:** `SymbolSequenceCodec`, `SymbolMultiton`, `SymbolIterator` over the
  embedded 500-base TP53 RefSeq fragment.
- **PNG:** pure-Rust chunk parser with CRC32, core `PredictiveFilter`
  unfiltering and `flate2` inflate; supports non-interlaced 8-bit grayscale, RGB
  and RGBA.
- **JPEG:** baseline grayscale encoder using `DiscreteCosineTransform`,
  `ScalarQuantizer`, standard Huffman tables and byte stuffing.
- **JPEG 2000:** simplified wavelet codec with CDF 9/7 lifting, quantization,
  zigzag and range coding.
- **LVQ:** adaptive codebook example over grayscale blocks.
- **MP3-style audio:** 576-sample granules with `WaveGenerator`, DCT,
  quantization and adaptive range coding.
- **VVC-style intra frame:** quadtree, intra prediction, DCT/quantization,
  range coding and deblocking.
- **MP4-style B/P frames:** motion prediction and LZ/range residual coding.
- **Utah teapot and splat examples:** Morton ordering, graph compression,
  splat LOD and fountain recovery on the public teapot OBJ.
- **Shared-dictionary telemetry:** baseline dictionary plus sparse residual
  frames through RFC 9842 `dcz`/`dcb` framing.
- **Learned examples:** quantized SIREN and tensor-train coordinate functions.

The fixture directory is `examples/resources/public/`; see its `README.md` for
source URLs and attribution.

## Testing strategy

- Tests are named after the component or functional area they cover, not after
  delivery phases; domain tests live beside that domain.
- `tests/` contains integration tests for core I/O, primitives, entropy,
  codes, signal/lossy, graphics/video, specialized, etc., including exact
  byte-for-byte wire vectors generated from the Java reference for the codec
  catalogue.
- `examples/tests/` contains fixture-backed example tests using
  `examples/resources/public/` (PNGSuite, libjpeg-turbo, OpenJPEG, Google
  Speech Commands, PhotoPrism MP4/VVC) and the Utah teapot OBJ.
- New codecs must include roundtrip, empty, single-symbol, all-byte-value,
  malformed-input and stream-decode tests where applicable. New classes also
  cover hint boundaries, truncated/corrupted input and lossy/error-bound or
  integrity-mismatch checks where relevant.
- Known-answer vectors: published FT8 payload CRC/parity bytes, Base-128
  protobuf vectors, ZigZag, standard CRC-32 and SHA-256 vectors, and Java
  wire vectors for prefix/dictionary/entropy codecs.

## CI and release

- `ci.yml` runs `cargo fmt --check`, `cargo clippy --workspace --all-targets`,
  `cargo test --workspace`, `cargo build --release --workspace` and
  `cargo doc --no-deps -p dcp-rust` on Linux, Windows and macOS.
- `release.yml` is tag-driven (`v*.*.*`): it validates, publishes the
  `dcp-rust` crate to crates.io using `CARGO_REGISTRY_TOKEN`, and creates a
  GitHub release with generated notes.
- The local development publish check is `cargo publish --dry-run`.
