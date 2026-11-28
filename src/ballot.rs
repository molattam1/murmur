//! Portable participant questionnaire. The artifact includes its fonts and runs offline.
use crate::{
    Result,
    field::{self, Spec},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::json;
use sha2::{Digest, Sha256};

const TEMPLATE: &str = include_str!("../web/ballot.html");
const SCRIPT: &str = include_str!("../web/ballot.js");

pub fn render(spec: &Spec) -> Result<String> {
    let design_id = field::design_id(spec)?;
    // Keep the analyst's numeric coding out of the participant's stimulus.
    let tasks: Vec<_> = spec
        .tasks
        .iter()
        .map(|task| {
            let options: Vec<_> = task
                .options
                .iter()
                .map(|option| {
                    json!({
                        "id":option.id,"label":option.label,"description":option.description
                    })
                })
                .collect();
            json!({"id":task.id,"options":options})
        })
        .collect();
    let public = json!({
        "title":spec.title,"audience":spec.audience,"question":spec.question,
        "design_id":design_id,"tasks":tasks
    });
    // A script element's HTML parser recognizes its closing tag even inside JSON.
    let payload = serde_json::to_string(&public)?.replace('<', "\\u003c");
    let css = include_str!("../web/ballot.css")
        .replace(
            "DM_SANS_DATA",
            &STANDARD.encode(include_bytes!("../web/fonts/dm-sans.woff2")),
        )
        .replace(
            "INSTRUMENT_SERIF_DATA",
            &STANDARD.encode(include_bytes!("../web/fonts/instrument-serif.woff2")),
        );
    // Browsers normalize line endings before checking an inline script hash.
    let script = SCRIPT.replace("\r\n", "\n");
    let html = TEMPLATE
        .replace(
            "SCRIPT_HASH",
            &STANDARD.encode(Sha256::digest(script.as_bytes())),
        )
        .replace(
            "/* FONT_LICENSES */",
            concat!(
                "/* ",
                include_str!("../web/fonts/DM-Sans-LICENSE.txt"),
                "\n",
                include_str!("../web/fonts/Instrument-Serif-LICENSE.txt"),
                " */"
            ),
        )
        .replace("/* BALLOT_CSS */", &css)
        .replace("/* BALLOT_JS */", &script);
    // Insert user-supplied text last so strings resembling template tokens remain literal.
    Ok(html.replace("BALLOT_JSON", &payload))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_stimulus_preserves_literal_text_and_omits_analyst_features() {
        let spec: Spec = serde_json::from_value(json!({
            "schema_version":1,"title":"Lamp </ScRiPt> BALLOT_JSON","audience":"Desk workers",
            "question":"Which lamp would you use?","features":["internal_cost_index"],
            "tasks":[{"id":"a","options":[
                {"id":"lamp","label":"Lamp","description":"Shade < 15 cm","features":[1]},
                {"id":"none","label":"Neither","description":"","features":[0]}
            ]}]
        }))
        .unwrap();
        let html = render(&spec).unwrap();
        let start = "<script type=\"application/json\" id=\"study\">";
        let public = html
            .split_once(start)
            .unwrap()
            .1
            .split_once("</script>")
            .unwrap()
            .0;
        assert!(!public.contains('<'));
        assert!(!html.contains("internal_cost_index"));
        let decoded: serde_json::Value = serde_json::from_str(public).unwrap();
        assert_eq!(decoded["title"], spec.title);
        assert_eq!(decoded["design_id"], field::design_id(&spec).unwrap());
        assert!(decoded["tasks"][0]["options"][0].get("features").is_none());
    }
}
