pub fn resolve<'a>(explicit: Option<&'a str>, package: &'a str) -> &'a str {
    explicit
        .map(|version| version.strip_prefix('v').unwrap_or(version))
        .filter(|version| !version.is_empty())
        .unwrap_or(package)
}
