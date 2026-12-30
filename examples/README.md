# DCP-Rust examples

Runnable example logic and fixture-backed tests live in the `examples`
workspace crate (`dcp-rust-examples`, library name `dcp_examples`). The crate is
compiled with the library and its tests run as part of
`cargo test --workspace`.

## Inventory

| Example | Rust module / entry point | Notes |
|---|---|---|
| DNA | `dna::dna_compression_example` | Real TP53 fragment `NM_000546.6:1-500`; unique DNA symbols via `SymbolMultiton` / `SymbolIterator` |
| PNG decode | `image::png_decoder::PngDecoder` / `image::png_decoding_example` | Non-interlaced 8-bit grayscale, RGB and RGBA PNG; validates CRC and all filters; inflate via `flate2` |
| JPEG encode | `image::jpeg_encoder::JpegEncoder` / `image::jpeg_encoding_example` | Baseline grayscale JPEG with DCT, quantization, standard Huffman tables and bit stuffing |
| JPEG 2000 encode | `image::jpeg2000_example` / `image::jpeg2000_encoder` | Simplified JPEG 2000-style grayscale codec using CDF 9/7 lifting DWT, ScalarQuantizer and range coding |
| LVQ image | `image::lvq_image_example` | MLL-style adaptive LVQ codebook and index stream |
| MP3 audio | `audio::mp3_audio_example` | Simplified MP3-style 576-sample granules: WaveGenerator, DCT, ScalarQuantizer + adaptive range coding |
| MP4 video | `video::mp4_bp_frame_example` | I/B/P GOP with `MotionPredictor`, LZ/range residuals, display vs coding order |
| VVC video | `video::vvc_frame_example` / `video::vvc_frame_codec` | Simplified VVC-style intra frame with quadtree, intra prediction, DCT quantization, range coding and deblocking |
| Next-gen video | `video::next_gen_video_example` | MP4 B/P GOPs + VVC intra frames with 1/8-rate temporal latent conditioning, blended refresh and film-grain side channel |
| Audio/radio | `radio::next_gen_radio_audio_example` | Factorized + semantic-first multi-scale RVQ with progressive-hint quality layers, sinusoidal vocoder frames, APRS Base-91, FT8 CRC + LDPC(174,91) and LT fountain coding |
| Codec showcase | `codec_showcase_example` | Core and extended byte codecs on synthetic and public dataset payloads plus actual MP4/VVC/JPEG 2000 files |
| Teapot mesh | `graphics::teapot_mesh_compression_example` | Real Utah teapot OBJ vertex load, Morton ordering and frame-of-reference compression |
| Teapot splat LOD | `graphics::teapot_splat_lod_example` | Teapot vertices as Gaussian splats: Morton clusters, residual reconstruction and wavelet attribute atlas |
| Teapot graph | `graphics::teapot_graph_compression_example` | Composable graph compression on real teapot faces: Morton vertex order, CSR adjacency, delta varints and range coding |
| Splat fountain LOD | `graphics::teapot_splat_fountain_example` | Teapot splat cluster parents and residuals as progressive fountain symbols |
| Shared-dictionary telemetry | `radio::shared_dictionary_telemetry_example` | Telemetry baseline dictionary plus sparse residual frames through RFC 9842 dcz/dcb framing |
| Event-camera Morton | `graphics::event_camera_morton_example` | Sparse event stream, 3D Morton ordering, quadtree timestamp deltas and prefix coherence |
| Tensor-train coordinate | `learned::tensor_train_coordinate_example` | Analytic 2D coordinate function stored as quantized TT cores, packed and queried by contraction |
| SIREN coordinate | `learned::siren_coordinate_example` | Quantized SIREN coordinate model training/evaluation example |

Shared helpers: `example_metrics` (`psnr`, `snr`, `relative_error`),
`example_streams` (encode/decode adapters and varints), and `common` (fixture
path resolution).

## Run and test

```sh
cargo test --workspace
cargo test -p dcp-rust-examples
cargo doc --no-deps -p dcp-rust-examples
```

The example modules expose `run()` functions (and format-specific helpers)
rather than Java-style `main` methods, so they can be called directly from
tests and other Rust programs.

## Public datasets

The tests include the same small fixtures as DCP-Java under
`examples/resources/public/`:

- PNGSuite `basn2c08.png` from libpng.
- libjpeg-turbo `testorig.jpg`.
- Google Speech Commands v2 `bed.wav`.
- Actual MP4/H.264 (`90rotation.mp4`) and VVC/H.266 (`bbb_360p.vvc`) samples
  from the PhotoPrism sample media library.
- OpenJPEG-generated JPEG 2000 codestream `gray.j2k`.
- Utah teapot OBJ (`model/teapot.obj`).
- NCBI RefSeq TP53 transcript fragment `NM_000546.6:1-500` embedded in the DNA
  example.

See `resources/public/README.md` for URLs and attribution.

## Scope

These examples are realistic, testable demonstrations of DCP usage rather than
full replacements for production MP3/MP4/JPEG/PNG SDKs:

- JPEG encoding is baseline 8-bit grayscale; JPEG 2000 is a simplified
  wavelet-based example codec, not a full ISO 15444 codestream encoder.
- PNG decoding covers non-interlaced 8-bit color types 0, 2 and 6; DEFLATE uses
  `flate2`.
- MP3 encoding is a simplified spectral frame pipeline using DCP `RangeCodec`,
  not a compliant MPEG Layer III bitstream encoder.
- VVC is a simplified intra-frame demonstration using DCP
  transform/quantization/intra prediction primitives, not an H.266/VVC bitstream
  implementation.
- MP4 B/P frames demonstrate GOP ordering, motion prediction and residual
  codecs, not an ISO BMFF/H.264/HEVC container encoder.
- Actual MP4/VVC/JPEG 2000 fixture tests validate real container/codestream
  signatures and roundtrip the real file bytes through DCP codecs.
- LVQ follows the adaptive codebook approach from the MLL project using DCP bit
  stream primitives.
