//! Layer 0: core constants for John Kafka.

pub const PROJECT_NAME: &str = "john-kafka";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub const EXIT_PASS: i32 = 0;
pub const EXIT_BLOCKED: i32 = 1;
pub const EXIT_TOOL_ERROR: i32 = 2;

pub const DEFAULT_SYNTAX_PREFILTER_THRESHOLD: usize = 2;
pub const MAX_CARD_LINES: usize = 15;

/// Kanji characters that legitimately precede `葉` in everyday Japanese compounds
/// (e.g. 言葉, 秋葉原, 落ち葉, 紅葉, 千葉, 茶葉).
pub const LEAF_PRECEDING_COMPOUND_CHARS: &[char] = &[
    '言', '若', '紅', '落', '千', '秋', '双', '枯', '新', '青', '広', '針', '茶', '稲', '松',
    '万', 'い',
];

/// Japanese particles/punctuation that follow standalone `葉` when used as a literal
/// calque of English "leaf" (e.g. 葉が, 葉を, 葉に, 葉から, 葉は, 葉の, 葉で).
pub const LEAF_FOLLOWING_PARTICLES: &[char] = &[
    'が', 'を', 'は', 'に', 'の', 'で', 'と', 'か', 'も', 'へ', 'ま', 'よ', '、', '。',
];
