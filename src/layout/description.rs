use super::{
    DescriptionPosition, PromptLayout, clean, isolated, plain_boundaries, styled_text,
    text::ellipsize,
};

pub(crate) fn normalized(raw: Option<&str>) -> Option<String> {
    raw.map(|text| clean(text).trim().to_owned())
        .filter(|text| !text.is_empty())
}

pub(crate) fn compose(
    rows: Vec<String>,
    raw: Option<&str>,
    layout: &PromptLayout,
    width: usize,
) -> Vec<String> {
    compose_with_matches(
        rows,
        raw,
        layout,
        width,
        &[],
        &console::Style::new().for_stderr().yellow(),
    )
}

pub(crate) fn compose_with_matches(
    mut rows: Vec<String>,
    raw: Option<&str>,
    layout: &PromptLayout,
    width: usize,
    indices: &[usize],
    match_style: &console::Style,
) -> Vec<String> {
    let Some(description) = normalized(raw) else {
        return rows;
    };
    // Caller ANSI is removed before library-owned match spans enter clipping/styling.
    let description = crate::search::highlight(&description, indices, match_style);
    if layout.description_position == DescriptionPosition::Inline && rows.len() == 1 {
        // Allocate to the complete themed label first, including markers, suffixes and outer indentation.
        let label_width = console::measure_text_width(&rows[0]);
        if label_width >= width {
            return rows;
        }
        let separator = clean(&layout.description_separator);
        let separator_width = console::measure_text_width(&separator);
        let remaining = width - label_width;
        if separator_width >= remaining {
            return rows;
        }
        let fitted = ellipsize(&description, remaining - separator_width);
        let annotation = styled_text(&layout.description_style, &format!("{separator}{fitted}"));
        let composed = plain_boundaries(format!("{}{}", rows[0], isolated(&annotation)));
        // An empty separator can let Unicode sequences join across fields; never sacrifice the label.
        if console::measure_text_width(&composed) <= width {
            rows[0] = composed;
        }
    } else {
        // Descriptions are outside the item hook so checked/focused label attributes cannot color them.
        let annotation = styled_text(&layout.description_style, &description);
        rows.push(format!("     {}", plain_boundaries(isolated(&annotation))));
    }
    rows
}
