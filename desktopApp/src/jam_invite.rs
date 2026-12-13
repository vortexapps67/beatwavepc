pub const ORIGIN: &str = "https://bitchord.kushagrasingh.in";
pub const CODE_LENGTH: usize = 6;

pub fn parse(value: Option<&str>) -> Option<String> {
    let text = value?.trim();
    let prefix = format!("{ORIGIN}/invite/");
    if text.len() < prefix.len() {
        return None;
    }
    let (head, rest) = text.split_at(prefix.len());
    if !head.eq_ignore_ascii_case(&prefix) {
        return None;
    }
    let code = rest
        .split('?')
        .next()
        .unwrap_or("")
        .split('#')
        .next()
        .unwrap_or("");
    if code.len() != CODE_LENGTH || !code.chars().all(char::is_alphanumeric) {
        return None;
    }
    Some(code.to_ascii_uppercase())
}

pub fn url(code: &str) -> String {
    format!("{ORIGIN}/invite/{}", code.to_ascii_uppercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_reads_the_code_out_of_an_invite_url() {
        assert_eq!(
            Some("ABC123".to_string()),
            parse(Some(&format!("{ORIGIN}/invite/ABC123")))
        );
    }

    #[test]
    fn a_code_is_normalised_to_upper_case() {
        assert_eq!(
            Some("ABC123".to_string()),
            parse(Some(&format!("{ORIGIN}/invite/abc123")))
        );
    }

    #[test]
    fn query_and_fragment_are_ignored() {
        assert_eq!(
            Some("ABC123".to_string()),
            parse(Some(&format!("{ORIGIN}/invite/ABC123?utm=x")))
        );
        assert_eq!(
            Some("ABC123".to_string()),
            parse(Some(&format!("{ORIGIN}/invite/ABC123#top")))
        );
    }

    #[test]
    fn another_host_is_not_an_invite_even_with_the_same_path() {
        assert_eq!(None, parse(Some("https://example.com/invite/ABC123")));
    }

    #[test]
    fn plain_http_is_refused() {
        assert_eq!(
            None,
            parse(Some("http://bitchord.kushagrasingh.in/invite/ABC123"))
        );
    }

    #[test]
    fn a_wrong_length_code_is_refused() {
        assert_eq!(None, parse(Some(&format!("{ORIGIN}/invite/ABC12"))));
        assert_eq!(None, parse(Some(&format!("{ORIGIN}/invite/ABC1234"))));
    }

    #[test]
    fn rubbish_is_refused_rather_than_guessed_at() {
        assert_eq!(None, parse(None));
        assert_eq!(None, parse(Some("")));
        assert_eq!(None, parse(Some("ABC123")));
    }

    #[test]
    fn a_built_url_round_trips() {
        assert_eq!(Some("ZZ99QQ".to_string()), parse(Some(&url("zz99qq"))));
    }
}
