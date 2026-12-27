//! Projeto Starc sintético, escrito como o código do Starc 0.8 o escreve
//! (corelib/data_layer/database.cpp, structure_model.cpp, text_model_text_item.cpp,
//! character_model.cpp, location_model.cpp).

use rusqlite::Connection;

pub const PNG: &[u8] = &[
    0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0x0d, b'I', b'H', b'D', b'R', 0, 0, 0,
    1, 0, 0, 0, 1, 8, 6, 0, 0, 0,
];

/// Constrói um `.starc` mínimo com o esquema e o XML que o Starc 0.8 escreve. Serve os testes
/// e o exemplo `make_starc_fixture`; não é usado pela aplicação.
pub fn synthetic_starc() -> Vec<u8> {
    let c = Connection::open_in_memory().unwrap();
    c.execute_batch(
        "CREATE TABLE system_variables (variable TEXT PRIMARY KEY ON CONFLICT REPLACE, value TEXT NOT NULL);
         CREATE TABLE documents (id INTEGER PRIMARY KEY AUTOINCREMENT, uuid TEXT UNIQUE NOT NULL, type INTEGER NOT NULL DEFAULT(0), content BLOB DEFAULT(NULL), synced_at TEXT DEFAULT(NULL));",
    )
    .unwrap();
    let put = |uuid: &str, ty: i64, content: &[u8]| {
        c.execute(
            "INSERT INTO documents (uuid, type, content) VALUES (?1, ?2, ?3)",
            rusqlite::params![uuid, ty, content],
        )
        .unwrap();
    };
    let structure = r#"<?xml version="1.0"?>
<document mime-type="application/x-starc/document/structure" version="1.0">
<item uuid="{s1}" type="application/x-starc/document/screenplay" name="Mar&amp;é" draft_name="" color="" draft_color="" visible="true">
<item uuid="{s1t}" type="application/x-starc/document/screenplay/title-page" name="Titulo" visible="true"/>
<item uuid="{s1x}" type="application/x-starc/document/screenplay/text" name="Texto" visible="true"/>
</item>
<item uuid="{c1}" type="application/x-starc/document/comicbook" name="Tiras" visible="true">
<item uuid="{c1x}" type="application/x-starc/document/comicbook/text" name="Texto" visible="true"/>
</item>
<item uuid="{chars}" type="application/x-starc/document/characters" name="Personagens" visible="true">
<item uuid="{ch1}" type="application/x-starc/document/character" name="Maria" visible="true"/>
</item>
<item uuid="{locs}" type="application/x-starc/document/locations" name="Locais" visible="true">
<item uuid="{lo1}" type="application/x-starc/document/location" name="Cais" visible="true"/>
</item>
<item uuid="{n1}" type="application/x-starc/document/text" name="Ideias" visible="true"/>
<item uuid="{mm}" type="application/x-starc/document/mind-map" name="Mapa" visible="true"/>
</document>"#;
    put("{struct}", 1, structure.as_bytes());
    let screenplay = r#"<?xml version="1.0"?>
<document mime-type="application/x-starc/document/screenplay/text" version="1.0">
<scene uuid="{a}" plots=""><number value="1"/><title><![CDATA[]]></title><description><![CDATA[x]]></description><content>
<scene_heading><v><![CDATA[EXT. CAIS - DIA]]></v></scene_heading>
<action><v><![CDATA[O vento levanta as velas.]]></v></action>
<character><v><![CDATA[MARIA]]></v></character>
<dialogue><v><![CDATA[Chegámos tarde &amp; cansados.]]></v></dialogue>
<character><v><![CDATA[ZÉ (V.O.)]]></v></character>
<dialogue><v><![CDATA[Nunca é tarde.]]></v></dialogue>
</content></scene>
<scene uuid="{b}" plots=""><content>
<scene_heading><v><![CDATA[INT. TASCA - NOITE]]></v></scene_heading>
<action><v><![CDATA[Silêncio.]]></v></action>
</content></scene>
</document>"#;
    put("{s1x}", 10104, screenplay.as_bytes());
    let comic = r#"<document mime-type="application/x-starc/document/comicbook/text" version="1.0">
<folder uuid="{p1}" type="page"><content></content></folder>
<page_heading><v><![CDATA[PÁGINA 1]]></v></page_heading>
</document>"#;
    // formato real das BDs: página e vinheta são grupos; aqui basta o parágrafo dentro de <content>
    let comic = comic.replace("<folder uuid=\"{p1}\" type=\"page\"><content></content></folder>\n<page_heading><v><![CDATA[PÁGINA 1]]></v></page_heading>", "<page uuid=\"{p1}\"><content><page_heading><v><![CDATA[PÁGINA 1]]></v></page_heading><panel_heading><v><![CDATA[VINHETA 1]]></v></panel_heading><description><v><![CDATA[Plano geral.]]></v></description><character><v><![CDATA[MARIA]]></v></character><dialogue><v><![CDATA[Olá]]></v></dialogue></content></page>");
    put("{c1x}", 10203, comic.as_bytes());
    put("{img1}", 101, PNG);
    put("{img2}", 101, b"not an image");
    let ch = r#"<?xml version="1.0"?>
<document mime-type="application/x-starc/document/character" version="1.0">
<name><![CDATA[Maria]]></name><color><![CDATA[#ff0000]]></color><story_role><![CDATA[0]]></story_role><age><![CDATA[30]]></age>
<one_sentence_description><![CDATA[Capitã do cais.]]></one_sentence_description>
<long_description><![CDATA[Volta &amp; meia desaparece.]]></long_description>
<photos><photo><![CDATA[{img1}]]></photo><photo><![CDATA[{img2}]]></photo><photo><![CDATA[{missing}]]></photo></photos>
</document>"#;
    put("{ch1}", 30001, ch.as_bytes());
    let lo = r#"<document mime-type="application/x-starc/document/location" version="1.0">
<name><![CDATA[Cais]]></name><one_sentence_description><![CDATA[Porto velho]]></one_sentence_description><long_description><![CDATA[]]></long_description>
</document>"#;
    put("{lo1}", 40001, lo.as_bytes());
    let note = r#"<document mime-type="application/x-starc/document/text" version="1.0">
<heading_1><v><![CDATA[Ideias]]></v></heading_1><text><v><![CDATA[Uma tempestade.]]></v></text><text><v><![CDATA[]]></v></text><text><v><![CDATA[Um farol.]]></v></text>
</document>"#;
    put("{n1}", 100002, note.as_bytes());
    put("{mm}", 100003, b"<document/>");
    let data = c.serialize(rusqlite::DatabaseName::Main).unwrap();
    data.to_vec()
}
