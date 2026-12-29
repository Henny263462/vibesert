use super::*;

fn show(paras: &[Para]) -> Vec<String> {
    let line = |para: &Para| {
        format!("{}{}{}", ">".repeat(para.quote), if para.mark.is_empty() { String::new() } else { format!("{} ", para.mark) }, para.text())
    };
    paras.iter().map(line).collect()
}

#[test]
fn turns_a_page_into_paragraphs() {
    let page = "<style>x{}</style><h2>Titel</h2><div><p>Eins <b>zwei</b>\n  drei<br>vier</p></div><ol><li>a</li><li>b<ul><li>c</li></ul></li></ol>\
        <blockquote><p>alt</p></blockquote><p style='display: none'>weg</p><table><tr><td>Raum</td><td>A 12</td></tr></table><hr>";
    let paras = html(page);
    assert_eq!(show(&paras), ["Titel", "Eins zwei drei\nvier", "1. a", "2. b", "• c", ">alt", "Raum  A 12", ""]);
    assert_eq!(paras[0].kind, Kind::Head);
    assert!(paras[1].runs[1].bold && paras[1].runs[1].text == "zwei");
    assert_eq!((paras[4].deep, paras[7].kind), (1, Kind::Rule));
}

#[test]
fn keeps_links_and_never_shows_scripts() {
    let paras = html("<p>Siehe <a href='https://a.example/x'>hier</a>.<script>alert(1)</script></p>");
    assert_eq!(paras[0].runs[1].link.as_deref(), Some("https://a.example/x"));
    assert_eq!(paras[0].text(), "Siehe hier.");
}

#[test]
fn reads_plain_mails() {
    let paras = plain("Hallo,\nsiehe https://a.example/x.\n\n> alt\n> mehr\n\nGruß");
    assert_eq!(show(&paras), ["Hallo,\nsiehe https://a.example/x.", ">alt\nmehr", "Gruß"]);
    assert_eq!(paras[0].runs[1].link.as_deref(), Some("https://a.example/x"));
}
