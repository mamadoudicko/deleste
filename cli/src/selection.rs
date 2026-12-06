//! The numbers the user chose, as typed: `1 2 5-8`.

/// The one flag `remove` understands.
pub const PERMANENT: &str = "--permanent";

/// Numbers from `arguments`, in order and without repeats. Anything that isn't
/// a number from 1 to `last` is refused, and so are an unknown flag and
/// choosing nothing: a mistyped command must never remove something.
pub fn numbers(arguments: &[String], last: usize) -> Result<Vec<usize>, String> {
    let mut chosen = Vec::new();
    for argument in arguments.iter().filter(|argument| *argument != PERMANENT) {
        if argument.starts_with('-') && argument.parse::<i64>().is_err() {
            return Err(format!(
                "“{argument}” is not an option. Nothing was removed."
            ));
        }
        for part in argument.split(',').filter(|part| !part.is_empty()) {
            let (from, to) =
                range(part).ok_or_else(|| format!("“{part}” is not a number from the list."))?;
            if from == 0 || to > last || from > to {
                return Err(format!(
                    "“{part}” is not in the list, which goes from 1 to {last}."
                ));
            }
            chosen.extend(
                (from..=to)
                    .filter(|number| !chosen.contains(number))
                    .collect::<Vec<_>>(),
            );
        }
    }
    if chosen.is_empty() {
        return Err(
            "Say which numbers to remove, such as `deleste-cli remove 1 2 5-8`.".to_string(),
        );
    }
    Ok(chosen)
}

/// `7` is 7 to 7; `5-8` is 5 to 8.
fn range(part: &str) -> Option<(usize, usize)> {
    let Some((from, to)) = part.split_once('-') else {
        let number = part.parse().ok()?;
        return Some((number, number));
    };
    Some((from.parse().ok()?, to.parse().ok()?))
}
