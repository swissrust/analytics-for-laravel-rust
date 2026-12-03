//! Keeps what identifies a person out of what is stored.

/// The longest an error's message is kept.
const LONGEST_MESSAGE: usize = 200;

/// An error's message as it is stored. Messages are written by scripts, and scripts put all
/// sorts of things into them, so what looks like it could identify somebody is taken out:
/// email addresses, long numbers, tokens, and what follows the `?` of an address.
pub(crate) fn scrubbed(message: &str) -> String {
    let words: Vec<String> = message.split_whitespace().map(scrubbed_word).collect();

    words.join(" ").chars().take(LONGEST_MESSAGE).collect()
}

fn scrubbed_word(word: &str) -> String {
    // An address keeps its host and its path. What follows `?` or `#` is dropped, and so is a
    // user name or a password in front of the host.
    if let Some(start) = word.find("http://").or_else(|| word.find("https://")) {
        let end = word[start..]
            .find(['?', '#'])
            .map_or(word.len(), |offset| start + offset);
        let (scheme, rest) = word[start..end].split_once("://").unwrap_or_default();
        let (authority, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
        let host = authority.rsplit('@').next().unwrap_or_default();

        return format!("{}{scheme}://{host}{path}", &word[..start]);
    }
    if let Some((_, domain)) = word.split_once('@')
        && domain.contains('.')
    {
        return "[email]".to_owned();
    }

    let core = word.trim_matches(|character: char| !character.is_ascii_alphanumeric());
    let looks_like_a_token = core.len() >= 20
        && core.chars().any(|character| character.is_ascii_digit())
        && core
            .chars()
            .any(|character| character.is_ascii_alphabetic())
        && core.chars().all(|character| {
            character.is_ascii_alphanumeric()
                || matches!(character, '_' | '-' | '.' | '=' | '+' | '/')
        });
    if looks_like_a_token {
        return word.replace(core, "[redacted]");
    }

    without_long_numbers(word)
}

/// Six digits in a row or more are an ID, a phone number, or a card: not part of what went wrong.
fn without_long_numbers(word: &str) -> String {
    let mut cleaned = String::with_capacity(word.len());
    let mut digits = String::new();
    let flush = |digits: &mut String, cleaned: &mut String| {
        cleaned.push_str(if digits.len() >= 6 {
            "[number]"
        } else {
            digits
        });
        digits.clear();
    };

    for character in word.chars() {
        if character.is_ascii_digit() {
            digits.push(character);
        } else {
            flush(&mut digits, &mut cleaned);
            cleaned.push(character);
        }
    }
    flush(&mut digits, &mut cleaned);

    cleaned
}

/// The path of a script, without its host and its query: `/build/app.js`.
pub(crate) fn script_path(source: &str) -> String {
    let path = match source.split_once("://") {
        Some((_, rest)) => rest.find('/').map_or("", |start| &rest[start..]),
        None => source,
    };
    if path.is_empty() {
        return String::new();
    }

    crate::hit::stored_path(path)
}

/// A screen's width as it is stored: one of four sizes, not the exact width, which would help
/// tell one visitor from another.
pub(crate) fn screen_size(width: i32) -> i32 {
    match width {
        ..576 => 390,
        576..992 => 768,
        992..1440 => 1280,
        _ => 1920,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_could_identify_somebody_is_taken_out_of_a_message() {
        assert_eq!(scrubbed("x is not a function"), "x is not a function");
        assert_eq!(
            scrubbed("No user anna.meier@example.com found"),
            "No user [email] found"
        );
        assert_eq!(
            scrubbed("Failed to fetch https://shop.test/orders/7?token=s3cret&email=a@b.ch now"),
            "Failed to fetch https://shop.test/orders/7 now"
        );
        assert_eq!(
            scrubbed("Order 1234567890 not found (code 404)"),
            "Order [number] not found (code 404)"
        );
        assert_eq!(
            scrubbed("GET https://anna:hunter2@shop.test/api#frag failed"),
            "GET https://shop.test/api failed"
        );
        assert_eq!(
            scrubbed("Bad token 'eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9'."),
            "Bad token '[redacted]'."
        );
        assert_eq!(scrubbed("  many\n   spaces  "), "many spaces");
        assert_eq!(scrubbed(&"long ".repeat(100)).len(), LONGEST_MESSAGE);
        assert_eq!(
            scrubbed("Cannot read properties of undefined (reading 'internationalization')"),
            "Cannot read properties of undefined (reading 'internationalization')"
        );
    }

    #[test]
    fn a_script_is_known_by_its_path() {
        assert_eq!(
            script_path("https://shop.test/build/app.js?v=3"),
            "/build/app.js"
        );
        assert_eq!(script_path("/build/app.js"), "/build/app.js");
        assert_eq!(script_path("https://cdn.example.com"), "");
        assert_eq!(script_path(""), "");
    }

    #[test]
    fn a_screen_is_stored_as_one_of_four_sizes() {
        assert_eq!(screen_size(375), 390);
        assert_eq!(screen_size(414), 390);
        assert_eq!(screen_size(820), 768);
        assert_eq!(screen_size(1366), 1280);
        assert_eq!(screen_size(2560), 1920);
    }
}
