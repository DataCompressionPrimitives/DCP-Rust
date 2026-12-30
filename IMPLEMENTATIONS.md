# Implementations

This document lists the DCP primitives and links to their Rust implementations in `DCP-Rust`. The Rust port mirrors the Java reference classes, package layout, algorithms, wire formats and validation behaviour.

### Bit I/O Library

| Feature | Implemented | Filename |
| ----------------------------: | :-----------: | ------------------------------------------------------------ |
| BitInputStream (read bits) | Yes | [BitInputStream](src/io/mod.rs) |
| BitOutputStream (write bits) | Yes | [BitOutputStream](src/io/mod.rs) |

### Bits

| Feature | Implemented | Filename |
| ------------------------: | :-----------: | ------------------------------------------------------------------ |
| Bit | Yes | [Bit](src/entities/bit/mod.rs) |
| BitBuffer | Yes | [BitBuffer](src/entities/bit/bit_buffer.rs) |
| BitStreamSerializable | Yes | [BitStreamSerializable](src/entities/bit/bit_stream_serializable.rs) |

### Primitives & Variable Length Code Primitives

| Primitive | Implemented | Filename |
| --------------------: | :-----------: | --------------------------------------------------------------------- |
| Integer | Yes | [Integer](src/entities/primitives/integer.rs) |
| Unsigned Integer | Yes | [UnsignedInteger](src/entities/primitives/unsigned_integer.rs) |
| Decimal | Yes | [Decimal](src/entities/primitives/decimal.rs) |
| VarUnsignedInteger | Yes | [VarUnsignedInteger](src/entities/primitives/var_unsigned_integer.rs) |
| UnaryInteger | Yes | [UnaryInteger](src/entities/primitives/unary_integer.rs) |
| Elias Coded Integer (Gamma, Delta, Omega) | Yes | [EliasGammaInteger](src/entities/primitives/elias_gamma_integer.rs), [EliasDeltaInteger](src/entities/primitives/elias_delta_integer.rs), [EliasOmegaInteger](src/entities/primitives/elias_omega_integer.rs) |
| Even Rodeh Coded Integer | Yes | [EvenRodehInteger](src/entities/primitives/even_rodeh_integer.rs) |
| Taboo Coded Integer | Yes | [TabooInteger](src/entities/primitives/taboo_integer.rs) |
| Levenstein Coded Integer | Yes | [LevensteinInteger](src/entities/primitives/levenstein_integer.rs) |
| Comma Coded Integer | Yes | [CommaInteger](src/entities/primitives/comma_integer.rs) |
| Escape Coded Integer | Yes | [EscapeInteger](src/entities/primitives/escape_integer.rs) |
| Golomb Coded Integer | Yes | [GolombInteger](src/entities/primitives/golomb_integer.rs) |
| Gamma Golomb Coded Integer | Yes | [GammaGolombInteger](src/entities/primitives/gamma_golomb_integer.rs) |
| Exponential Golomb Coded Integer | Yes | [ExponentialGolombInteger](src/entities/primitives/exponential_golomb_integer.rs) |
| Rice Coded Integer | Yes | [RiceInteger](src/entities/primitives/rice_integer.rs) |
| Adaptive Rice Coded Integer | Yes | [AdaptiveRiceInteger](src/entities/primitives/adaptive_rice_integer.rs) |
| Fibonacci Coded Integer | Yes | [FibonacciInteger](src/entities/primitives/fibonacci_integer.rs) |
| Boldi Vigna Zeta Coded Integer | Yes | [BoldiVignaInteger](src/entities/primitives/boldi_vigna_integer.rs) |

### Large Integer Primitives

| Primitive | Implemented | Filename |
| --------------------: | :-----------: | -------------- |
| Big Unsigned Integer | Yes | [BigUnsignedInteger](src/entities/primitives/big_unsigned_integer.rs) |
| Big Integer | Yes | [BigInteger](src/entities/primitives/big_integer.rs) |
| Big Decimal | Yes | [BigDecimal](src/entities/primitives/big_decimal.rs) |

### Array Primitives

| Primitive | Implemented | Filename |
| -------------: | :-----------: | -------------- |
| Array | Yes | [Array](src/entities/array/array.rs) |
| Indexed Array | Yes | [IndexedArray](src/entities/array/indexed_array.rs) |
| Sparse Array | Yes | [SparseArray](src/entities/array/sparse_array.rs) |

### Symbol Primitives

| Primitive | Implemented | Filename |
| ----------------------: | :-----------: | -------------------------------------------------------- |
| Smaz Coded String | Yes | [SmazCodec](src/entities/codes/dictionary/smaz_codec.rs) |
| Varicode String | Yes | [VaricodeCodec](src/entities/codes/dictionary/varicode_codec.rs) |
| Morse Coded String | Yes | [MorseCodec](src/entities/codes/dictionary/morse_codec.rs) |
| Variable Name Coded String | Yes | [VariableNameCodec](src/entities/codes/dictionary/variable_name_codec.rs) |
| Symbol Table | Yes | [SymbolTable](src/entities/symbol/symbol_table.rs) |
| Generic Trie | Yes | [Trie](src/entities/symbol/trie.rs), [StringTrie](src/entities/symbol/string_trie.rs) |

### Object Primitives

| Primitive | Implemented | Filename |
| ------------: | :-----------: | -------------- |
| Map SerDe | Yes | [MapSerDe](src/entities/object/map_ser_de.rs) |
| Object SerDe | Yes | [ObjectSerDe](src/entities/object/object_ser_de.rs) |

### Statistical and Adaptive Encoding

| Feature | Implemented | Filename |
| ----------------------------------- | :-----------: | -------------- |
| Shannon Fano Coding and SerDe | Yes | [ShannonFanoCodec](src/entities/codes/statistical/shannon_fano_codec.rs) |
| Tunstall Coding and SerDe | Yes | [TunstallCodec](src/entities/codes/statistical/tunstall_codec.rs) |
| Huffman Tree Coding and SerDe | Yes | [HuffmanCodec](src/entities/codes/statistical/huffman_codec.rs) |
| Arithmetic Encoding and SerDe | Yes | [ArithmeticCodec](src/entities/codes/statistical/arithmetic_codec.rs) |
| ANS Encoding and SerDe | Yes | [AnsCodec](src/entities/codes/statistical/ans_codec.rs) |
| Start-Stop Encoding and SerDe | Yes | [StartStopInteger](src/entities/primitives/start_stop_integer.rs) |
| Delta Encoding and SerDe | Yes | [DeltaCodec](src/entities/codes/dictionary/delta_codec.rs) |
| Range Encoding and SerDe | Yes | [RangeCodec](src/entities/codes/statistical/range_codec.rs) |
| Roaring Bitmaps and SerDe | Yes | [RoaringBitmap](src/entities/codes/dictionary/roaring_bitmap.rs) |

### Contextual Encoding

| Feature | Implemented | Filename |
| ----------------------------------- | :-----------: | -------------- |
| CABAC and SerDe | Yes | [CabacCodec](src/entities/codes/statistical/cabac_codec.rs) |
| BWT and SerDe (Regular, SuffixTree) | Yes | [BurrowsWheelerCodec](src/entities/codes/statistical/burrows_wheeler_codec.rs) (Regular) |
| ACB and SerDe | Yes | [AcbCodec](src/entities/codes/statistical/acb_codec.rs) |
| DMC and SerDe | Yes | [DmcCodec](src/entities/codes/statistical/dmc_codec.rs) |
| CTW and SerDe | Yes | [CtwCodec](src/entities/codes/statistical/ctw_codec.rs) |
| PPM and SerDe | Yes | [PpmCodec](src/entities/codes/statistical/ppm_codec.rs) |
| RLE and SerDe | Yes | [RunLengthCodec](src/entities/codes/dictionary/run_length_codec.rs) |
| MTF and SerDe | Yes | [MoveToFrontCodec](src/entities/codes/dictionary/move_to_front_codec.rs) |

### Dictionary Encoding

| Feature | Implemented | Filename |
| ----------------------------: | :-----------: | -------------- |
| Byte Pair Encoding and SerDe | Yes | [BpeCodec](src/entities/codes/dictionary/bpe_codec.rs) |
| N-Gram Coding and SerDe | Yes | [NgramCodec](src/entities/codes/statistical/ngram_codec.rs) |
| LZW Encoding and SerDe | Yes | [LzwCodec](src/entities/codes/dictionary/lzw_codec.rs) |
| LZ Encoding and SerDe | Yes | [LzCodec](src/entities/codes/dictionary/lz_codec.rs) |
| Discrete Wavelet Transform (Haar/5-3/9-7) | Yes | [DiscreteWaveletTransform](src/entities/signal/discrete_wavelet_transform.rs) |
| Modified DCT (MDCT) | Yes | [ModifiedDiscreteCosineTransform](src/entities/signal/modified_discrete_cosine_transform.rs) |
| Time-Series Codec (Delta-of-Delta / XOR Doubles) | Yes | [TimeSeriesCodec](src/entities/specialized/time_series_codec.rs) |
| Rank/Select and Wavelet Tree | Yes | [RankSelectBitVector](src/entities/succinct/rank_select_bit_vector.rs), [WaveletTree](src/entities/succinct/wavelet_tree.rs) |
| Learned Latent Compression Interface | Yes | [LatentResidualCodec](src/entities/entropy/latent_residual_codec.rs), [LatentHyperprior](src/entities/entropy/latent_hyperprior.rs), [LaplaceLatentEntropyModel](src/entities/entropy/laplace_latent_entropy_model.rs) |
| LZ77 Match Finder (hash chains) | Yes | [Lz77MatchFinder](src/entities/codes/dictionary/lz77_match_finder.rs) |
| ZStandard and SerDe | Yes | [ZstandardCodec](src/entities/codes/dictionary/zstandard_codec.rs) |
| Snappy Encoding and SerDe | Yes | [SnappyCodec](src/entities/codes/dictionary/snappy_codec.rs) |
| Brotli and SerDe | Yes | [BrotliCodec](src/entities/codes/dictionary/brotli_codec.rs) |

### Iterators

| Feature | Implemented | Filename |
| --------------------: | :-----------: | -------------- |
| ZigZag Iterator | Yes | [ZigZagIterator](src/entities/iterator/zig_zag_iterator.rs) |
| Slurm Iterator | Yes | [SlurmIterator](src/entities/iterator/slurm_iterator.rs) |
| Interleaving Iterator | Yes | [InterleavingIterator](src/entities/iterator/interleaving_iterator.rs) |

### Lossy Encoding

| Feature | Implemented | Filename |
| ------------------------------------: | :-----------: | -------------- |
| Dimensional Sampler and SerDe | Yes | [DimensionalSampler](src/entities/lossy/dimensional_sampler.rs) |
| Eigenvalue Sampler and SerDe | Yes | [EigenvalueSampler](src/entities/lossy/eigenvalue_sampler.rs) |
| HyperLogLog Sampler and SerDe | Yes | [HyperLogLog](src/entities/lossy/hyper_log_log.rs) |
| Dynamic Range Transformer and SerDe | Yes | [DynamicRangeTransformer](src/entities/lossy/dynamic_range_transformer.rs) |
| Differencial Transformer and SerDe | Yes | [DifferentialTransformer](src/entities/lossy/differential_transformer.rs) |
| Exponential Range Transformer and SerDe | Yes | [ExponentialRangeTransformer](src/entities/lossy/exponential_range_transformer.rs) |
| Clustering Transformer and SerDe | Yes | [ClusteringTransformer](src/entities/lossy/clustering_transformer.rs) |
| Banding Transformer and SerDe | Yes | [BandingTransformer](src/entities/lossy/banding_transformer.rs) |
| Scalar Quantizer and SerDe | Yes | [ScalarQuantizer](src/entities/lossy/scalar_quantizer.rs) |
| Vector Quantizer and SerDe | Yes | [VectorQuantizer](src/entities/lossy/vector_quantizer.rs) |
| Fractal Transformer and SerDe | Yes | [FractalTransformer](src/entities/lossy/fractal_transformer.rs) |
| Periodic Wave Transformers and SerDe | Yes | [PeriodicWaveTransformer](src/entities/lossy/periodic_wave_transformer.rs) |
| Polynomial Equation Quantizer and SerDe | Yes | [PolynomialEquationQuantizer](src/entities/lossy/polynomial_equation_quantizer.rs) |
| Bloom Filter Quantizer and SerDe | Yes | [BloomFilterQuantizer](src/entities/lossy/bloom_filter_quantizer.rs) |
| Regression / Learning Transformer and SerDe | Yes | [RegressionTransformer](src/entities/lossy/regression_transformer.rs) |

### Specialized Data Encoding

| Feature | Implemented | Filename |
| ----------------------------------------: | :-----------: | -------------- |
| Color Format Convertor | Yes | [ColorFormatConvertor](src/entities/specialized/color_format_convertor.rs) |
| Wave Generator | Yes | [WaveGenerator](src/entities/specialized/wave_generator.rs) |
| Motion Predictor | Yes | [MotionPredictor](src/entities/specialized/motion_predictor.rs) |
| Background Value Finder | Yes | [BackgroundValueFinder](src/entities/specialized/background_value_finder.rs) |
| Shape Binner | Yes | [ShapeBinner](src/entities/specialized/shape_binner.rs) |
| Stream Delta Encoder | Yes | [StreamDeltaEncoder](src/entities/codes/dictionary/stream_delta_encoder.rs) |
| FFT / DCT Signal Math | Yes | [FastFourierTransform](src/entities/signal/fast_fourier_transform.rs), [DiscreteCosineTransform](src/entities/signal/discrete_cosine_transform.rs) |
| Predictive Filtering (None/Sub/Up/Average/Paeth) | Yes | [PredictiveFilter](src/entities/specialized/predictive_filter.rs) |
| Canonical Huffman Encoding and SerDe | Yes | [CanonicalHuffmanCodec](src/entities/codes/statistical/canonical_huffman_codec.rs), [CanonicalHuffman](src/entities/codes/statistical/canonical_huffman.rs) |
| Walsh-Hadamard Transform | Yes | [HadamardTransform](src/entities/signal/hadamard_transform.rs) |
| Rolling Hash and Content-Defined Chunking | Yes | [RollingHash](src/entities/specialized/rolling_hash.rs), [ContentDefinedChunker](src/entities/specialized/content_defined_chunker.rs) |
| Perceptual Weights and Masking Hooks | Yes | [PerceptualWeights](src/entities/specialized/perceptual_weights.rs) |
| Adaptive Huffman Encoding and SerDe | Yes | [AdaptiveHuffmanCodec](src/entities/codes/statistical/adaptive_huffman_codec.rs) |
| Interleaved rANS Encoding and SerDe | Yes | [InterleavedAnsCodec](src/entities/codes/statistical/interleaved_ans_codec.rs) |
| Integer Lifting Wavelet Variants | Yes | [DiscreteWaveletTransform](src/entities/signal/discrete_wavelet_transform.rs) |
| Quadtree Partitioning | Yes | [Quadtree](src/entities/specialized/quadtree.rs) |
| Intra Prediction | Yes | [IntraPredictor](src/entities/specialized/intra_predictor.rs) |
| Deblocking Loop Filter | Yes | [LoopFilter](src/entities/specialized/loop_filter.rs) |
| Frame-of-Reference + Bit Packing | Yes | [FrameOfReference](src/entities/codes/dictionary/frame_of_reference.rs) |
| Byte Stream Split (32/64-bit) | Yes | [ByteStreamSplit](src/entities/codes/dictionary/byte_stream_split.rs) |
| FSST Static Symbol Table | Yes | [FsstCodec](src/entities/codes/dictionary/fsst_codec.rs) |
| ALP Lossless Float Compression | Yes | [AlpCodec](src/entities/codes/dictionary/alp_codec.rs) |
| Base-128 Varint | Yes | [Base128Varint](src/entities/primitives/base128_varint.rs) |

### Composable Foundations, Containers and Integrity

| Feature | Implemented | Filename |
| -------------------------------: | :-----------: | ----------------------------------------------------------------- |
| Invertible Bit-Stream Transform | Yes | [BitStreamTransform](src/entities/transform/bit_stream_transform.rs) |
| Transform + Codec Composition | Yes | [ChainedBitStreamCodec](src/entities/transform/chained_bit_stream_codec.rs) |
| Progressive Decoder Hint | Yes | [ProgressiveHint](src/entities/bit/progressive_hint.rs) |
| Seekable Independent Chunks | Yes | [SeekableChunkCodec](src/entities/bit/seekable_chunk_codec.rs) |
| Configurable CRC (including FT8 0x6757) | Yes | [Crc](src/entities/integrity/crc.rs) |
| SHA-256 Digest Helpers | Yes | [Sha256](src/entities/integrity/sha256.rs) |
| Buffering Codec Marker | Yes | [BufferingBitStreamCodec](src/entities/bit/bit_stream_codec.rs) |
| Tabled ANS (tANS) Codec | Yes | [TansCodec](src/entities/codes/statistical/tans_codec.rs) |
| Transform Graph DAG Framing | Yes | [TransformGraphCodec](src/entities/transform/transform_graph_codec.rs) |
| Compressed-Domain Query Helpers | Yes | [CompressedQuerySupport](src/entities/succinct/compressed_query_support.rs) |
| RFC 9842 dcb Shared Dictionary Framing | Yes | [DcbCodec](src/entities/codes/dictionary/dcb_codec.rs), [SharedDictionaryHint](src/entities/codes/dictionary/shared_dictionary_hint.rs) |
| RFC 9842 dcz Shared Dictionary Framing | Yes | [DczCodec](src/entities/codes/dictionary/dcz_codec.rs) |
| Use-As-Dictionary / Available-Dictionary Helpers | Yes | [DictionaryTransportSupport](src/entities/codes/dictionary/dictionary_transport_support.rs) |
| Group-Wise INT4/INT3/NF4 Quantization + Outliers | Yes | [GroupWiseQuantizer](src/entities/lossy/group_wise_quantizer.rs) |
| Token Arithmetic Coding (caller distributions) | Yes | [TokenArithmeticCodec](src/entities/codes/statistical/token_arithmetic_codec.rs) |
| Error-Bounded Orthogonal Block Float Compression | Yes | [OrthogonalBlockFloatCodec](src/entities/lossy/orthogonal_block_float_codec.rs) |
| Seeded Sparse-Sign JL Sketching | Yes | [JohnsonLindenstraussSketch](src/entities/lossy/johnson_lindenstrauss_sketch.rs) |
| KV-Cache Delta Coding + Channel Outliers | Yes | [KvCacheDeltaCodec](src/entities/lossy/kv_cache_delta_codec.rs) |
| Matryoshka Ordered-Prefix Vector Quantization | Yes | [MatryoshkaVectorQuantizer](src/entities/lossy/matryoshka_vector_quantizer.rs) |
| Top-K Sparse Delta + Error Feedback | Yes | [TopKSparseDeltaCodec](src/entities/lossy/top_k_sparse_delta_codec.rs) |
| Symplectic Particle Integrator | Yes | [SymplecticIntegrator](src/entities/specialized/symplectic_integrator.rs) |
| Event-Camera Quadtree + Timestamp Deltas | Yes | [EventCameraQuadtree](src/entities/specialized/event_camera_quadtree.rs) |
| Tensor-Train / MPS Core Packing | Yes | [TensorTrainPacking](src/entities/lossy/tensor_train_packing.rs) |
| SIREN Coordinate Demo | Yes | [SirenCoordinateExample](examples/src/learned/siren_coordinate_example.rs) |
| Gaussian Splat Morton LOD + Residuals | Yes | [GaussianSplatLod](src/entities/graphics/gaussian_splat_lod.rs) |
| Quaternion Slerp Spline | Yes | [QuaternionSpline](src/entities/graphics/quaternion_spline.rs) |
| Error-Bounded Keyframe Decimation | Yes | [KeyframeDecimator](src/entities/specialized/keyframe_decimator.rs) |
| Blendshape Mutual-Exclusion Bitmasks | Yes | [BlendshapeMask](src/entities/graphics/blendshape_mask.rs) |
| Motion-Matching Feature Index | Yes | [MotionMatchingIndex](src/entities/graphics/motion_matching_index.rs) |
| Spherical-Harmonic Lightmap Probe | Yes | [SphericalHarmonicProbe](src/entities/graphics/spherical_harmonic_probe.rs) |
| XOR Rollback State Deltas | Yes | [XorRollbackDelta](src/entities/specialized/xor_rollback_delta.rs) |
| 3D Morton Ordering | Yes | [Morton3D](src/entities/graphics/morton3d.rs) |
| Smallest-Three Quaternion Packing + Stage | Yes | [SmallestThreeQuaternion](src/entities/graphics/smallest_three_quaternion.rs), [SmallestThreeQuaternionTransform](src/entities/graphics/smallest_three_quaternion_transform.rs) |
| Octahedral Unit-Normal Packing + Stage | Yes | [OctahedralNormal](src/entities/graphics/octahedral_normal.rs), [OctahedralNormalTransform](src/entities/graphics/octahedral_normal_transform.rs) |
| Real-World 3D Mesh Example (Utah Teapot) | Yes | [TeapotMeshCompressionExample](examples/src/graphics/teapot_mesh_compression_example.rs) |
| Splat Attribute Atlas + Wavelet | Yes | [SplatAttributeAtlas](src/entities/graphics/splat_attribute_atlas.rs) |
| Meshlet Cluster Page (Local Indices) | Yes | [MeshletClusterPage](src/entities/graphics/meshlet_cluster_page.rs) |
| Texture Endpoint/Selector Transcoding | Yes | [TextureBlockTranscoder](src/entities/graphics/texture_block_transcoder.rs) |
| Virtual Texture Mip Deltas | Yes | [VirtualTextureMipDelta](src/entities/graphics/virtual_texture_mip_delta.rs) |
| Pose-Space Deformation Matrices | Yes | [PoseSpaceDeformation](src/entities/graphics/pose_space_deformation.rs) |
| 1/8-Rate Latent Temporal Conditioning | Yes | [LatentTemporalConditioner](src/entities/video/latent_temporal_conditioner.rs) |
| Film-Grain Side Channel | Yes | [FilmGrainSideChannel](src/entities/video/film_grain_side_channel.rs) |
| L2-Normalized Factorized RVQ | Yes | [FactorizedRvq](src/entities/audio/factorized_rvq.rs) |
| APRS Base-91 | Yes | [AprsBase91](src/entities/radio/aprs_base91.rs) |
| FT8 77-bit Payload + CRC-14 Framing | Yes | [Ft8CrcFrame](src/entities/radio/ft8_crc_frame.rs) |
| Next-Gen Video Example | Yes | [NextGenVideoExample](examples/src/video/next_gen_video_example.rs) |
| Teapot Splat LOD Example | Yes | [TeapotSplatLodExample](examples/src/graphics/teapot_splat_lod_example.rs) |
| Audio/Radio Example | Yes | [NextGenRadioAudioExample](examples/src/radio/next_gen_radio_audio_example.rs) |
| FT8/FT4 LDPC(174,91) Parity + Verification | Yes | [Ft8Ldpc](src/entities/radio/ft8_ldpc.rs) |
| Sinusoidal Vocoder Frame Coding | Yes | [SinusoidalVocoder](src/entities/audio/sinusoidal_vocoder.rs) |
| Semantic-First Multi-Scale Audio RVQ + ProgressiveHint | Yes | [SemanticAudioRvq](src/entities/audio/semantic_audio_rvq.rs) |
| LT/Raptor XOR Fountain Coding + StreamCodec Hint | Yes | [XorFountainCodec](src/entities/radio/xor_fountain_codec.rs) |
| Teapot Graph Compression Example | Yes | [TeapotGraphCompressionExample](examples/src/graphics/teapot_graph_compression_example.rs) |
| Splat Fountain LOD Example | Yes | [TeapotSplatFountainExample](examples/src/graphics/teapot_splat_fountain_example.rs) |
| Shared-Dictionary Telemetry Example | Yes | [SharedDictionaryTelemetryExample](examples/src/radio/shared_dictionary_telemetry_example.rs) |
| Event-Camera Morton Example | Yes | [EventCameraMortonExample](examples/src/graphics/event_camera_morton_example.rs) |
| Tensor-Train Coordinate Example | Yes | [TensorTrainCoordinateExample](examples/src/learned/tensor_train_coordinate_example.rs) |
