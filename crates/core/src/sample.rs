//! Project templates and the sample project. All text here is our own.

use serde::{Deserialize, Serialize};

use crate::model::{Kind, NodeId, Project};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Template {
    #[default]
    Blank,
    Novel,
    ShortStory,
    NonFiction,
}

impl Template {
    pub const ALL: [Template; 4] = [
        Template::Blank,
        Template::Novel,
        Template::ShortStory,
        Template::NonFiction,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Template::Blank => "Blank",
            Template::Novel => "Novel",
            Template::ShortStory => "Short Story",
            Template::NonFiction => "Non-Fiction",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Template::Blank => "An empty manuscript and a research folder.",
            Template::Novel => "Chapters and scenes, with character and place sheets.",
            Template::ShortStory => "A single run of scenes and a notes folder.",
            Template::NonFiction => "Parts and sections, with a folder for sources.",
        }
    }

    pub fn parse(s: &str) -> Option<Template> {
        Template::ALL.into_iter().find(|t| {
            t.name().eq_ignore_ascii_case(s)
                || serde_json::to_value(t)
                    .ok()
                    .and_then(|v| v.as_str().map(String::from))
                    == Some(s.to_string())
        })
    }
}

/// A new project from `template`.
pub fn from_template(template: Template, title: &str) -> Project {
    let mut p = Project::new(title);
    match template {
        Template::Blank => {
            p.add(p.draft, None, Kind::Text, "Untitled")
                .expect("draft exists");
        }
        Template::Novel => {
            let ch = folder(p.draft, &mut p, "Chapter 1");
            p.node_mut(ch).expect("added").label = Some(0);
            let sc = text(ch, &mut p, "Scene 1", "");
            p.node_mut(sc).expect("added").label = Some(1);
            let chars = p.add_root("Characters");
            let sheet = text(chars, &mut p, "Character Sketch", CHARACTER_SHEET);
            p.node_mut(sheet).expect("added").include_in_compile = false;
            let places = p.add_root("Places");
            let sheet = text(places, &mut p, "Setting Sketch", PLACE_SHEET);
            p.node_mut(sheet).expect("added").include_in_compile = false;
            folder(p.research, &mut p, "Notes");
        }
        Template::ShortStory => {
            text(p.draft, &mut p, "Opening", "");
            text(p.draft, &mut p, "Middle", "");
            text(p.draft, &mut p, "Ending", "");
            folder(p.research, &mut p, "Notes");
        }
        Template::NonFiction => {
            let part = folder(p.draft, &mut p, "Introduction");
            text(part, &mut p, "Section 1", "");
            let part = folder(p.draft, &mut p, "Part One");
            text(part, &mut p, "Section 1", "");
            folder(p.research, &mut p, "Sources");
        }
    }
    p
}

fn folder(parent: NodeId, p: &mut Project, title: &str) -> NodeId {
    p.add(parent, None, Kind::Folder, title)
        .expect("parent exists")
}

fn text(parent: NodeId, p: &mut Project, title: &str, body: &str) -> NodeId {
    let id = p
        .add(parent, None, Kind::Text, title)
        .expect("parent exists");
    p.node_mut(id).expect("added").text = body.to_string();
    id
}

const CHARACTER_SHEET: &str =
    "# Name\n\n**Role in the story:**\n\n**Wants:**\n\n**Fears:**\n\n**How they change:**\n";
const PLACE_SHEET: &str = "# Place\n\n**What it looks like:**\n\n**What it sounds and smells like:**\n\n**Why it matters to the story:**\n";

/// Sets a scene's metadata.
fn meta(p: &mut Project, id: NodeId, synopsis: &str, label: usize, status: usize) {
    let n = p.node_mut(id).expect("added");
    n.synopsis = synopsis.to_string();
    n.label = Some(label);
    n.status = Some(status);
}

/// "The Salt Road", a short sample novel in progress.
pub fn sample_project() -> Project {
    let mut p = Project::new("The Salt Road");
    p.author = "M. Vanterpool".to_string();
    p.targets.manuscript_words = 80_000;
    p.targets.session_words = 1_000;

    let ch1 = folder(p.draft, &mut p, "Chapter 1: The Ferry");
    meta(
        &mut p,
        ch1,
        "Ines leaves the island for the first time.",
        0,
        2,
    );
    let s = text(ch1, &mut p, "Last boat out", SCENE_1);
    meta(
        &mut p,
        s,
        "Ines boards the last ferry of the season with her grandmother's letter and no plan.",
        1,
        3,
    );
    p.node_mut(s).expect("added").target_words = 600;
    let s = text(ch1, &mut p, "The man with the gulls", SCENE_2);
    meta(
        &mut p,
        s,
        "A stranger feeding gulls on deck knows the name on her letter.",
        1,
        2,
    );
    p.node_mut(s).expect("added").target_words = 600;

    let ch2 = folder(p.draft, &mut p, "Chapter 2: Harbour Town");
    meta(
        &mut p,
        ch2,
        "The mainland is louder than she expected.",
        0,
        1,
    );
    let s = text(ch2, &mut p, "Arrival", SCENE_3);
    meta(
        &mut p,
        s,
        "Rain, cranes, a shuttered salt warehouse with her family's name above the door.",
        1,
        1,
    );
    let s = text(ch2, &mut p, "The warehouse", "");
    meta(
        &mut p,
        s,
        "Ines breaks in. The ledgers are still there, and someone has been reading them.",
        1,
        0,
    );
    let s = text(ch2, &mut p, "What if the letter is a forgery?", "");
    meta(
        &mut p,
        s,
        "Idea: Teodor wrote the letter himself to lure her here.",
        2,
        0,
    );
    p.node_mut(s).expect("added").include_in_compile = false;

    let ch3 = folder(p.draft, &mut p, "Chapter 3: The Ledger");
    meta(
        &mut p,
        ch3,
        "The family's debt is older than the warehouse.",
        0,
        0,
    );
    let s = text(ch3, &mut p, "Columns of names", "");
    meta(
        &mut p,
        s,
        "Every page lists a debt paid in salt, and the last entry is in her own hand.",
        4,
        0,
    );

    let chars = p.add_root("Characters");
    let c = text(chars, &mut p, "Ines Calder", INES);
    meta(
        &mut p,
        c,
        "Twenty-two, stubborn, never left the island.",
        3,
        2,
    );
    p.node_mut(c).expect("added").include_in_compile = false;
    let c = text(chars, &mut p, "Teodor Brask", TEODOR);
    meta(
        &mut p,
        c,
        "Feeds gulls, lies easily, owes her grandmother a life.",
        3,
        1,
    );
    p.node_mut(c).expect("added").include_in_compile = false;

    let places = p.add_root("Places");
    let pl = text(places, &mut p, "Skerry Island", SKERRY);
    p.node_mut(pl).expect("added").include_in_compile = false;
    let pl = text(
        places,
        &mut p,
        "Harbour Town",
        "Cranes, rain, gulls. The salt warehouse on Quay Street.",
    );
    p.node_mut(pl).expect("added").include_in_compile = false;

    let notes = folder(p.research, &mut p, "Salt trade");
    text(
        notes,
        &mut p,
        "How salt was traded",
        "Notes on evaporation pans, brine, and why a coast town would keep its accounts in salt.",
    );
    p
}

const SCENE_1: &str = "The ferry sounded its horn twice, which meant the gangway would come up whether or not Ines was on it.\n\nShe ran the last twenty metres with the suitcase banging against her knee. The deckhand caught her wrist and pulled, and then the island was a strip of grey behind the railing and there was nothing to do but stand there, breathing, holding the letter.\n\nIt was three lines long. Her grandmother had written it in pencil, in the careful capitals she used for shopping lists: *GO TO THE WAREHOUSE. ASK FOR TEODOR. DON'T LET HIM KEEP THE BOOK.*\n\nThere had been no warehouse on Skerry for forty years. There had never been a Teodor that Ines knew of. And her grandmother had been buried on Tuesday.\n\nThe wind turned the paper over in her hand as if it wanted to read the back.";

const SCENE_2: &str = "He was on the stern deck with a paper bag of bread, and the gulls had decided he was the most important man alive.\n\n\"They'll follow you all the way across,\" Ines said.\n\n\"That's the idea.\" He didn't look at her. \"Somebody should arrive with a welcome.\"\n\nShe meant to walk past. Instead she found herself saying the name, the way you press on a bruise to see if it still hurts. \"Do you know a Teodor?\"\n\nThe man threw the last of the bread into the air and the birds folded around it like a fist.\n\n\"Everyone on this crossing knows a Teodor,\" he said. \"The question is which one you're looking for, and whether he wants to be found.\"";

const SCENE_3: &str = "Harbour Town smelled of diesel and wet rope. The rain came sideways off the water and found every gap in her coat.\n\nThe warehouse was where the letter said it would be, at the end of Quay Street, between a chandler's and a shop that sold nothing but clocks. Its doors were chained. Above them, in letters so faded she had to step back into the road to read them, was her own surname.\n\n**CALDER & DAUGHTERS — SALT.**\n\nShe stood in the rain long enough that a car slowed to see if she was all right.";

const INES: &str = "# Ines Calder\n\n**Role in the story:** Protagonist.\n\n**Wants:** To understand why her grandmother sent her away.\n\n**Fears:** That the island was the only place she could ever belong.\n\n**How they change:** Learns the family history is a debt she can choose not to pay.\n";

const TEODOR: &str = "# Teodor Brask\n\n**Role in the story:** Guide, liar, ally.\n\n**Wants:** The ledger, for reasons he won't say.\n\n**Fears:** Being remembered for what his father did.\n";

const SKERRY: &str = "A low island two hours off the coast. One shop, one church, the old salt pans flooded since the storm of '83. The ferry runs April to October.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_template_makes_a_valid_project() {
        for t in Template::ALL {
            let p = from_template(t, "X");
            p.validate().unwrap();
            assert!(!p.nodes[&p.draft].children.is_empty(), "{}", t.name());
            assert_eq!(Template::parse(t.name()), Some(t));
        }
        sample_project().validate().unwrap();
    }
}
