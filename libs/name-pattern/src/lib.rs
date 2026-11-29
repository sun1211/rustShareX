//! Name patterns and file-name rules: the `%y %mo ... %pn` evaluator, file-name sanitizing for every platform,
//! URL validation, and the region/even-size rules that used to sit in `$TS domain/rules`.
//!
//! Everything is pure: the clock, the random source, counters and file reads are passed in.

mod clock;
mod error;
mod evaluate;
mod file_names;
mod naming;
mod random;
mod regions;
pub mod screenshots;
mod tokens;
mod urls;
mod word_lists;

pub use clock::{NameClock, day_of_week_of, name_clock_at, week_of_year_first_day_monday};
pub use error::NameError;
pub use evaluate::{
    NameParseResult, NameParserContext, NameParserType, RandomLineReader, parse_name_pattern, path_root_of,
};
pub use file_names::{NamePlatform, SanitizeOptions, sanitize_file_name, unique_file_name};
pub use naming::{
    DEFAULT_NAME_PATTERN, FileNameResult, NamingClock, NamingEnv, NamingMetadata, NamingSettings,
    get_file_name, preview_name_pattern,
};
pub use random::{BytesRandom, PatternRandom, SeededRandom};
pub use regions::{
    ANIMATED_IMAGE_CODECS, MINIMUM_REGION_SIZE, clamp_to_virtual_screen, is_even_size_required,
    is_region_big_enough, to_even_size,
};
pub use tokens::MAX_TOKEN_COUNT;
pub use urls::{
    ParsedUrl, build_query, encode_uri_component, fix_prefix, force_https, get_host_name,
    is_supported_input_url, is_valid_url, parse_url,
};
