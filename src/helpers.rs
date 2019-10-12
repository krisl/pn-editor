pub mod graph_renderer;

pub fn ending_less_path(path: String) -> String {
    if let Some(pos) = path.rfind('.') {
        let split = if let Some(sep) = path.rfind("/\\") {
            sep < pos
        } else {
            true
        };
        if split {
            path[0..pos].to_string()
        } else {
            path
        }
    } else {
        path
    }
}
