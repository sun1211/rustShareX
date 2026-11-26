//! Native implementations per OS. Until each native card lands (R4-12, R5-01..R5-08) the composition roots use
//! [`unsupported::Unsupported`], so the whole app builds and every call answers `Unsupported`.

pub mod system_audio;
pub mod unsupported;
