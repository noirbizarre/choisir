use super::{
    DescriptionPosition, PromptLayout, clean, isolated, plain_boundaries, text::ellipsize,
};

pub(crate) fn normalized(raw: Option<&str>) -> Option<String> {
    raw.map(|text| clean(text).trim().to_owned())
        .filter(|text| !text.is_empty())
}

pub(crate) fn compose(
    mut rows: Vec<String>,
    raw: Option<&str>,
    layout: &PromptLayout,
    width: usize,
) -> Vec<String> {
    let Some(description) = normalized(raw) else {
        return rows;
    };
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
        let annotation = layout
            .description_style
            .apply_to(format!("{separator}{fitted}"))
            .to_string();
        let composed = plain_boundaries(format!("{}{}", rows[0], isolated(&annotation)));
        // An empty separator can let Unicode sequences join across fields; never sacrifice the label.
        if console::measure_text_width(&composed) <= width {
            rows[0] = composed;
        }
    } else {
        // Descriptions are outside the item hook so checked/focused label attributes cannot color them.
        let annotation = layout.description_style.apply_to(description).to_string();
        rows.push(format!("     {}", plain_boundaries(isolated(&annotation))));
    }
    rows
}
