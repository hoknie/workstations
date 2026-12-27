pub(in crate::cli) fn parse_var(s: &str) -> Result<(String, String), String> {
    let (k, v) = s.split_once('=').ok_or("expected KEY=VALUE")?;
    if k.is_empty()
        || k.starts_with(|c: char| c.is_ascii_digit())
        || !k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return Err("invalid variable name".into());
    }
    Ok((k.into(), v.into()))
}
