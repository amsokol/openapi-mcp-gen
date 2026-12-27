//! How a thing of the contract is named in the code.

/// The words of a name in small letters with `_` between them: `list_books` for
/// `ListBooks`, `list-books` and `listBooks`. What is no letter or digit of ASCII is
/// left out.
#[must_use]
pub fn snake(name: &str) -> String {
    let letters: Vec<char> = name.chars().collect();
    let mut snake = String::new();
    for (index, letter) in letters.iter().enumerate() {
        if !letter.is_ascii_alphanumeric() {
            if !snake.is_empty() && !snake.ends_with('_') {
                snake.push('_');
            }
            continue;
        }
        let before = index.checked_sub(1).and_then(|before| letters.get(before));
        let after = letters.get(index + 1);
        // A capital begins a word after a small letter, and before one: `getURLOf`.
        let begins = letter.is_ascii_uppercase()
            && before.is_some_and(|before| {
                before.is_ascii_lowercase()
                    || before.is_ascii_digit()
                    || (before.is_ascii_uppercase() && after.is_some_and(char::is_ascii_lowercase))
            });
        if begins && !snake.ends_with('_') {
            snake.push('_');
        }
        snake.push(letter.to_ascii_lowercase());
    }
    snake.trim_end_matches('_').to_owned()
}

#[cfg(test)]
mod tests {
    use super::snake;

    #[test]
    fn words_are_parted_however_they_are_written() {
        for (name, expected) in [
            ("ListBooks", "list_books"),
            ("listBooks", "list_books"),
            ("list-books", "list_books"),
            ("list_books", "list_books"),
            ("List  Books!", "list_books"),
            ("getURLOfBook", "get_url_of_book"),
            ("GetISBN", "get_isbn"),
            ("books/v2.list", "books_v2_list"),
            ("Book2Shelf", "book2_shelf"),
            ("x-allowed-to", "x_allowed_to"),
            ("книги", ""),
        ] {
            assert_eq!(snake(name), expected, "{name}");
        }
    }
}
