//! FM view files (.fmf) served from /public (port of view-files.ts). Both player views export the same
//! attributes; the Hidden Attributes view adds Professionalism, CA and PA.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewFile {
    pub name: &'static str,
    pub href: &'static str,
    pub summary: &'static str,
}

pub const VIEW_STANDARD: ViewFile = ViewFile {
    name: "Standard view",
    href: "/SCOUT%20REPORTER%20Standard.fmf",
    summary: "All visible player attributes.",
};

/// Staff search view: every FM26 staff attribute plus job, club and personality. Used by Staff mode.
pub const VIEW_STAFF: ViewFile = ViewFile {
    name: "Staff view",
    href: "/SCOUT%20REPORTER%20Staff.fmf",
    summary: "Every staff attribute, preferred job, club and personality. For Staff mode.",
};

/// Squad screen views for Squad analysis: every attribute plus the team sheet (Picked), squad status
/// (Playing Time), injuries, happiness, personality and the coach's star ratings. The hidden one adds
/// Professionalism, CA and PA.
pub const VIEW_SQUAD: ViewFile = ViewFile {
    name: "Squad view",
    href: "/SCOUT%20REPORTER%20Squad.fmf",
    summary: "Your squad screen: every attribute plus team sheet, squad status, injuries and coach stars. For Squad analysis.",
};

pub const VIEW_SQUAD_HIDDEN: ViewFile = ViewFile {
    name: "Squad Hidden Attributes view",
    href: "/SCOUT%20REPORTER%20Squad%20Hidden%20Attributes.fmf",
    summary: "Squad view plus the hidden Professionalism, CA and PA.",
};

pub const VIEW_HIDDEN: ViewFile = ViewFile {
    name: "Hidden Attributes view",
    href: "/SCOUT%20REPORTER%20Hidden%20Attributes.fmf",
    summary: "Standard view plus the hidden Professionalism, CA and PA.",
};
