use std::fs;
use std::path::PathBuf;

fn trim_trailing_whitespace(s: &str) -> String {
    s.trim_end_matches(|c: char| c.is_whitespace()).to_string()
}

pub fn compare_outputs_standard(
    output_path: &PathBuf,
    answer_path: &PathBuf,
) -> bool {
    let output_content = fs::read_to_string(output_path).expect("Failed to read output file");
    let answer_content = fs::read_to_string(answer_path).expect("Failed to read answer file");

    let trimmed_output = trim_trailing_whitespace(&output_content);
    let trimmed_answer = trim_trailing_whitespace(&answer_content);
    trimmed_output == trimmed_answer
}

pub fn compare_outputs_strict(output_path: &PathBuf, answer_path: &PathBuf) -> bool {
    let output_content = fs::read_to_string(output_path).expect("Failed to read output file");
    let answer_content = fs::read_to_string(answer_path).expect("Failed to read answer file");

    output_content == answer_content
}
