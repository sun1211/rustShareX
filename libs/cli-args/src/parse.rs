//! Command-line parsing (Original: `CLIManager.ParseCommands` / `CLICommand`, flow 18 §1).

/// One parsed token: a command (hyphen) with an optional parameter, or a bare value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CliCommand {
    /// The token without its leading `-` for commands; the raw value for bare values.
    pub command: String,
    /// The value that followed the command.
    pub parameter: Option<String>,
    /// Started with a hyphen.
    pub is_command: bool,
}

/// The result of [`parse_command_line`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedCommandLine {
    /// The commands read before parsing stopped.
    pub commands: Vec<CliCommand>,
    /// False when an empty argument stopped parsing (the original's `argument[0]` throws and parsing ends there).
    pub ok: bool,
}

/// Pairs each hyphen command with the token that follows it.
pub fn parse_command_line<S: AsRef<str>>(args: &[S]) -> ParsedCommandLine {
    let mut commands: Vec<CliCommand> = Vec::new();
    // True while the last command can still take a parameter (only hyphen tokens can)
    let mut open = false;
    // Walk the arguments once, pairing each command with the value that follows it
    for arg in args {
        let arg = arg.as_ref();
        // An empty argument has no first character: the original throws here and stops
        if arg.is_empty() {
            return ParsedCommandLine { commands, ok: false };
        }
        // A new token starts a command (hyphen) or is a bare value; otherwise it is the parameter of the previous one
        if !open || arg.starts_with('-') {
            let is_command = arg.starts_with('-');
            commands.push(CliCommand {
                command: arg.strip_prefix('-').unwrap_or(arg).to_owned(),
                parameter: None,
                is_command,
            });
            open = is_command;
        } else if let Some(last) = commands.last_mut() {
            // The parameter closes the command: the next token starts fresh
            last.parameter = Some(arg.to_owned());
            open = false;
        }
    }
    ParsedCommandLine { commands, ok: true }
}

/// Original: `CLIManager.ParseCLI(string)`: double quotes group, whitespace separates.
pub fn split_command_line(line: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut in_quotes = false;
    let mut start = 0usize;
    // Scan character by character so quotes can group words
    for (i, c) in line.char_indices() {
        let next = i.saturating_add(c.len_utf8());
        // A token ends at whitespace outside quotes, or at the closing quote
        if (!in_quotes && c.is_whitespace()) || (in_quotes && c == '"') {
            // Skip empty tokens produced by repeated whitespace
            if let Some(token) = line.get(start..i).filter(|t| !t.is_empty()) {
                out.push(token.to_owned());
            }
            in_quotes = false;
            start = next;
        } else if c == '"' {
            // An opening quote starts a grouped token (the quote itself is dropped)
            in_quotes = true;
            start = next;
        }
    }
    // The last token has no trailing delimiter
    if let Some(rest) = line.get(start..).filter(|t| !t.is_empty()) {
        out.push(rest.to_owned());
    }
    out
}

/// Original: `CLICommand.CheckCommand`: case-insensitive equality on the command name.
pub fn is_command_named(command: &CliCommand, name: &str) -> bool {
    // An empty command never matches; names compare case-insensitively
    !command.command.is_empty() && command.command.to_lowercase() == name.to_lowercase()
}

/// `ApplicationCommandLine.IsCommandPresent(names...)`.
pub fn has_command(commands: &[CliCommand], names: &[&str]) -> bool {
    // Only hyphen tokens count, bare values never name a command
    commands
        .iter()
        .any(|c| c.is_command && names.iter().any(|n| is_command_named(c, n)))
}
