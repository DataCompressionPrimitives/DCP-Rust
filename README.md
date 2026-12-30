# Data Compression Primitives (DCP) for Rust

[![CI](https://github.com/DataCompressionPrimitives/DCP-Rust/actions/workflows/ci.yml/badge.svg)](https://github.com/DataCompressionPrimitives/DCP-Rust/actions/workflows/ci.yml)
[![Release](https://github.com/DataCompressionPrimitives/DCP-Rust/actions/workflows/release.yml/badge.svg)](https://github.com/DataCompressionPrimitives/DCP-Rust/actions/workflows/release.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

**DCP-Rust** is the Rust implementation of the Data Compression Primitives
project. It provides the same streaming bit primitives, variable-length integer
codes, symbol and array containers, and compression codec catalogue as the Java
reference implementation behind one small, consistent bit-stream API.

The repository is [DCP-Rust](https://github.com/DataCompressionPrimitives/DCP-Rust).
The crates.io package is `dcp-rust` and the library name is `dcp`; this avoids
the unrelated Couchbase DCP client already published as `dcp-rs`. The crate is
licensed under the MIT License.

[Developing](DEVELOP.md) | [Implementations](IMPLEMENTATIONS.md) | [Examples](examples/README.md) | [License](LICENSE)

## Quick start

```rust
use dcp::entities::bit::BitStreamCodec;
use dcp::entities::codes::HuffmanCodec;
use dcp::io::impls::{ByteArrayBitInputStream, ByteArrayBitOutputStream};

let codec = HuffmanCodec::new();
let input = b"compression primitives";

let mut encoded = ByteArrayBitOutputStream::new();
codec
    .encode_to(
        &mut encoded,
        &mut ByteArrayBitInputStream::new(input),
        Some(input.len() as i64),
    )
    .unwrap();
let compressed = encoded.into_bytes().unwrap();

let mut decoded = ByteArrayBitOutputStream::new();
codec
    .decode_from(
        &mut ByteArrayBitInputStream::new(&compressed),
        &mut decoded,
        Some(input.len() as i64),
    )
    .unwrap();
assert_eq!(decoded.into_bytes().unwrap(), input);
```

The library is `#![forbid(unsafe_code)]`. Byte-oriented codecs implement
`BitStreamCodec<Option<i64>>`: `Some(length)` is the Java `Long` length hint,
and `None` is allowed for self-describing formats. The hint is the number of
bytes to encode and, for `decode_from`, the number of decoded bytes to produce.

For streaming I/O use `ByteArrayBitInputStream` / `ByteArrayBitOutputStream`
around in-memory buffers, or `ChannelBitInputStream` / `ChannelBitOutputStream`
around any `std::io::Read` / `std::io::Write`. Both provide aligned byte fast
paths and expose `BitStreamMetrics` for counting bits and bytes.

## What is included

| Area | Examples |
|---|---|
| Bit I/O | Bit, BitBuffer, BitInputStream, BitOutputStream, metrics, byte fast paths |
| Variable-length integers | Elias, Golomb, Rice, Exponential Golomb, Fibonacci, Even-Rodeh, Levenshtein, Comma, Taboo, Escape, StartStop, Varint, Base-128 protobuf varint (unsigned/ZigZag), big integers |
| Arrays and containers | Array, IndexedArray, SparseArray, MapSerDe, ObjectSerDe, RoaringBitmap |
| Prefix and statistical codecs | Huffman, canonical Huffman, adaptive Huffman, Shannon-Fano, Tunstall, Arithmetic, Range, interleaved ANS, ACB, CABAC, DMC, CTW, PPM, N-gram |
| Dictionary and transform codecs | RLE, MTF, BPE, LZ77 (`LzCodec`), trie-backed LZW (`LzwCodec`), hash-chain `Lz77MatchFinder`, Snappy, Zstandard subset, Brotli, BWT, Delta |
| Signal math, transforms and filtering | `FastFourierTransform`, `DiscreteCosineTransform` (1D/2D), `DiscreteWaveletTransform` (float/int Haar/5-3/9-7 lifting), `ModifiedDiscreteCosineTransform` (direct + FFT fast path), `HadamardTransform`, `TimeSeriesCodec` (delta-of-delta, Gorilla XOR doubles), scalar/vector quantization, `PredictiveFilter`, `PerceptualWeights`, `WaveGenerator` |
| Video primitives | `Quadtree`, `IntraPredictor`, `MotionPredictor`, `LoopFilter` |
| Deduplication primitives | `RollingHash`, `ContentDefinedChunker` |
| Columnar/analytical primitives | `FrameOfReference` (FOR + bit-packing), `ByteStreamSplit` (32/64-bit BSS), `AlpCodec` (lossless float/double), `FsstCodec` (static substring dictionary) |
| Succinct structures | `RankSelectBitVector`, `WaveletTree` |
| Learned compression | `LatentHyperprior`, `LatentEntropyModel`, `LaplaceLatentEntropyModel`, `LatentResidualCodec` |
| Compose, progressive & integrity | `BitStreamTransform`, `ChainedBitStreamCodec`, `TransformGraphCodec`, `ProgressiveHint`, `SeekableChunkCodec`, configurable `Crc` (CRC-32 and FT8 0x6757), `Sha256`, `TansCodec`, `CompressedQuerySupport` |
| Shared-dictionary transport | RFC 9842 `DcbCodec`/`DczCodec` framing, `SharedDictionaryHint`, `DictionaryTransportSupport` |
| Video, audio & radio primitives | `LatentTemporalConditioner`, `FilmGrainSideChannel`, `FactorizedRvq`, `AprsBase91`, `Ft8CrcFrame`, `Ft8Ldpc`, `XorFountainCodec`, `SemanticAudioRvq`, `SinusoidalVocoder` |
| Tensor & dimensionality primitives | `GroupWiseQuantizer` (INT4/INT3/NF4 + outlier escape lanes), `OrthogonalBlockFloatCodec`, `JohnsonLindenstraussSketch`, `TokenArithmeticCodec`, `KvCacheDeltaCodec`, `MatryoshkaVectorQuantizer`, `TopKSparseDeltaCodec`, `SymplecticIntegrator`, `EventCameraQuadtree`, `TensorTrainPacking` |
| 3D graphics primitives | `Morton3D`, `SmallestThreeQuaternion`/`Transform`, `OctahedralNormal`/`Transform`, `GaussianSplatLod`, `SplatAttributeAtlas`, `MeshletClusterPage`, `TextureBlockTranscoder`, `VirtualTextureMipDelta`, `PoseSpaceDeformation`, `QuaternionSpline`, `BlendshapeMask`, `MotionMatchingIndex`, `SphericalHarmonicProbe`, `XorRollbackDelta` |
| Symbol codecs | Morse, Varicode, Smaz, VariableName, DNA-style `SymbolSequenceCodec`, generic `Trie<T>` and `StringTrie` |
| Lossy primitives | Banding, clustering, vector/scalar quantizers, PCA-style sampling, LVQ example, Bloom filter, HyperLogLog |
| Examples | DNA symbols, PNG decoding, baseline JPEG encoding, JPEG 2000 wavelet imaging, LVQ images, MP3-style audio, MP4-style I/P/B frames, VVC-style intra frame, next-gen video latents/grain, audio/radio RVQ/APRS/FT8, codec showcase, real Utah teapot mesh, splat LOD/fountain, composable graph compression, shared-dictionary telemetry, event-camera Morton and tensor-train coordinate examples |

See [IMPLEMENTATIONS.md](IMPLEMENTATIONS.md) for the full primitive-by-primitive
status table with source links.

## Use from another project

```toml
[dependencies]
dcp-rust = "0.2"
```

Import paths use the library name `dcp`:

```rust
use dcp::entities::codes::HuffmanCodec;
use dcp::entities::bit::BitStreamCodec;
```

## Port notes

The Rust port follows the Java reference implementation's architecture and
bit-exact wire formats: same package names, class names, codec payloads and
validation rules. Idiomatic Rust adaptations are documented in
[DEVELOP.md](DEVELOP.md): fallible constructors return `Result`, Java
`Long` hints become `Option<i64>`, Java overloads become distinct snake_case
methods, and Java nested types become sibling structs or modules.

The runnable examples live in the `examples` workspace crate
(`dcp-rust-examples`) and include fixture-backed tests using the same public
datasets as DCP-Java.

## Development

```sh
cargo test --workspace
cargo build --release --workspace
cargo doc --no-deps -p dcp-rust
cargo fmt --all -- --check
cargo clippy --workspace --all-targets
```

## License

MIT License. See [LICENSE](LICENSE).
