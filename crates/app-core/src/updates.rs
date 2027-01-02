//! Atualizações a partir de um repositório do GitHub: a parte que não depende do Tauri.
//!
//! O shell desktop (`src-tauri`) faz o pedido e a instalação; aqui ficam as regras que se podem
//! testar sem janela: de onde vem o `latest.json`, que repositórios são aceites e como se limpam
//! as notas da versão antes de chegarem à interface.

/// `dono/repositório` do GitHub, só com os caracteres que o GitHub permite. Recusa tudo o resto:
/// o valor entra num URL e vem de uma variável de compilação, por isso não se confia nele às cegas.
pub fn parse_repo(s: &str) -> Option<(&str, &str)> {
    let (owner, repo) = s.split_once('/')?;
    let ok = |p: &str| {
        !p.is_empty()
            && p.len() <= 100
            && p != "."
            && p != ".."
            && p.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    (ok(owner) && ok(repo)).then_some((owner, repo))
}

/// O ficheiro que o Tauri lê para saber se há versão nova. O GitHub redireciona
/// `releases/latest/download/...` para a última release publicada (rascunhos e pré-lançamentos
/// não contam).
pub fn latest_json_url(repo: &str) -> Option<String> {
    let (owner, repo) = parse_repo(repo)?;
    Some(format!(
        "https://github.com/{owner}/{repo}/releases/latest/download/latest.json"
    ))
}

/// Tag `v1.2.3` -> versão `1.2.3`. Só aceita `MAJOR.MINOR.PATCH` (com sufixo de pré-lançamento
/// opcional), porque é o que o Tauri e o instalador esperam.
pub fn version_from_tag(tag: &str) -> Option<String> {
    let v = tag.strip_prefix('v').unwrap_or(tag);
    let core = v.split(['-', '+']).next()?;
    let parts: Vec<&str> = core.split('.').collect();
    let numeric = parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.len() <= 9 && p.chars().all(|c| c.is_ascii_digit()));
    let rest = &v[core.len()..];
    // sufixo de pré-lançamento: vazio, ou `-x`/`+x` com pelo menos um caractere a seguir
    let suffix_ok = rest.is_empty()
        || (rest.len() > 1
            && rest
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '+' | '.')));
    (numeric && suffix_ok).then(|| v.to_string())
}

/// Notas da versão para mostrar: sem espaços nas pontas, sem caracteres de controlo e com um
/// limite de tamanho (o texto vem da internet).
pub fn clean_notes(body: &str) -> String {
    const MAX: usize = 4000;
    let cleaned: String = body
        .trim()
        .chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .collect();
    if cleaned.chars().count() <= MAX {
        return cleaned;
    }
    let mut cut: String = cleaned.chars().take(MAX).collect();
    cut.push('…');
    cut
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repo_names_are_checked() {
        assert_eq!(
            parse_repo("ana/script-forge"),
            Some(("ana", "script-forge"))
        );
        assert_eq!(parse_repo("Ana_1/Sf.app"), Some(("Ana_1", "Sf.app")));
        for bad in [
            "",
            "ana",
            "ana/",
            "/sf",
            "a/b/c",
            "a b/c",
            "ana/../x",
            "../sf",
            "ana/sf?x=1",
            "ana/sf#h",
            "ana@evil/sf",
            "ana/sf\n",
            ".//sf",
        ] {
            assert_eq!(parse_repo(bad), None, "{bad:?}");
        }
        assert_eq!(parse_repo(&format!("a/{}", "b".repeat(101))), None);
    }

    #[test]
    fn the_url_points_to_the_latest_release() {
        assert_eq!(
            latest_json_url("ana/sf").unwrap(),
            "https://github.com/ana/sf/releases/latest/download/latest.json"
        );
        assert!(latest_json_url("ana/sf/../x").is_none());
    }

    #[test]
    fn tags_become_versions() {
        assert_eq!(version_from_tag("v1.2.3").as_deref(), Some("1.2.3"));
        assert_eq!(version_from_tag("0.10.0").as_deref(), Some("0.10.0"));
        assert_eq!(
            version_from_tag("v1.2.3-beta.1").as_deref(),
            Some("1.2.3-beta.1")
        );
        for bad in [
            "",
            "v1",
            "v1.2",
            "v1.2.3.4",
            "va.b.c",
            "v1.2.x",
            "1.2.3 ",
            "v1..3",
            "v1.2.3-be ta",
            "v1.2.3-",
        ] {
            assert_eq!(version_from_tag(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn notes_are_trimmed_and_capped() {
        assert_eq!(clean_notes("  olá\u{7}\nmundo  "), "olá\nmundo");
        let long = "á".repeat(5000);
        let c = clean_notes(&long);
        assert_eq!(c.chars().count(), 4001);
        assert!(c.ends_with('…'));
    }
}
