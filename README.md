# Data Compression Primitives (DCP) for Rust

**DCP-Rust** is the Rust implementation of the Data Compression Primitives
project. It mirrors the Java reference implementation's streaming bit
primitives, variable-length integer codes, and codec architecture.

The GitHub repository is named [DCP-rs](https://github.com/DataCompressionPrimitives/DCP-rs).
The crates.io package name is `dcp-rust` and the library name is `dcp`. The
crate is licensed under the MIT License.

> The crates.io name `dcp-rs` is already used by an unrelated Couchbase DCP
> client library, so the Rust package is published as `dcp-rust`.

## Quick start

```rust
use dcp::entities::bit::BitStreamSerializable;
use dcp::entities::primitives::EliasGammaInteger;
use dcp::io::impls::{ByteArrayBitInputStream, ByteArrayBitOutputStream};

let value = EliasGammaInteger::new(13).unwrap();

let mut output = ByteArrayBitOutputStream::new();
value.write_to(&mut output).unwrap();
let bytes = output.into_bytes().unwrap();

let mut input = ByteArrayBitInputStream::new(&bytes);
let decoded = EliasGammaInteger::default().read_from(&mut input).unwrap();
assert_eq!(decoded.value(), 13);
```

## Design

1. **Everything is a bit stream.** Primitives implement
   `BitStreamSerializable`; codecs implement `BitStreamCodec<H>`.
2. **One streaming contract for codecs.** `encode_to` reads from a bit input
   stream and writes to a bit output stream; `decode_from` reverses it.
3. **Readable implementations.** Shared helpers keep bit conventions and
   validation consistent across codecs.

## Port status

The foundation and integer primitive layer are implemented and tested:

- **I/O:** `BitInputStream`, `BitOutputStream`, `BitStreamMetrics`,
  `ByteArrayBitInputStream`, `ByteArrayBitOutputStream`,
  `ChannelBitInputStream`, `ChannelBitOutputStream`.
- **Bit layer:** `Bit`, `BitBuffer`, `BitStreamSerializable`,
  `BitStreamCodec`, `BufferingBitStreamCodec`, `BitStreamCodecSupport`,
  `ProgressiveHint`.
- **Utilities:** `BitUtil`, `ZigZagUtil`, `Mix64Util`, `EntropyUtil`.
- **Primitives:** `Boolean`, `UnsignedInteger`, `Integer`, `Decimal`,
  `DecimalFormat`, `DecimalIntegral`, `IntegralDecimal`, `BigUnsignedInteger`,
  `BigInteger`, `BigDecimal`, `VarUnsignedInteger`, `Base128Varint`,
  `UnaryInteger`, `GolombInteger`, `ExponentialGolombInteger`,
  `GammaGolombInteger`, `RiceInteger`, `AdaptiveRiceInteger`,
  `EliasGammaInteger`, `EliasDeltaInteger`, `EliasOmegaInteger`,
  `FibonacciInteger`, `BoldiVignaInteger`, `CommaInteger`, `EscapeInteger`,
  `EvenRodehInteger`, `LevensteinInteger`, `StartStopInteger`,
  `TabooInteger`.

The codec catalogue, transforms, integrity helpers, domain packages
(graphics, video, audio, radio, lossy, signal, specialized, succinct) and
examples from DCP-Java are the next porting stages.

## Development

```sh
cargo test
cargo doc --no-deps
```

## License

MIT License. See [LICENSE](LICENSE).
