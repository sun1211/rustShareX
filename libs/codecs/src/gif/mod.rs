//! GIF reading, writing and quantising.

mod decoder;
mod frame_quantizer;
mod indexed;
mod lzw;
mod octree;
mod palette;
mod quantize;
mod writer;

pub use decoder::{DecodedGif, GifFrame, decode_gif, gif_frames_to_rgba};
pub use frame_quantizer::quantize_adaptive;
pub use indexed::{GifColor, IndexedImage};
pub use lzw::{lzw_compress, lzw_decompress};
pub use octree::quantize_octree;
pub use palette::{quantize_grayscale, quantize_to_palette};
pub use quantize::{encode_gif, quantize_image};
pub use writer::{AnimatedGifBuilder, AnimatedGifOptions, gif_frame, gif_header, gif_loop_block, save_gif};
