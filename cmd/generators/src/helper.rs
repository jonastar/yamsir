use std::collections::HashMap;

pub struct Helper {
    decompiled_path: String,
}

impl Helper {
    pub fn new(decompiled_path: String) -> Self {
        let decompiled_path = decompiled_path.trim_end_matches('/').to_string();
        Self { decompiled_path }
    }

    pub fn get_java_file_path(&self, java_path: &str) -> String {
        let relative_path = java_path.replace('.', "/");
        format!("{}/{}.java", self.decompiled_path, relative_path)
    }

    pub fn get_file_path(&self, relative_path: &str) -> String {
        format!("{}/{}", self.decompiled_path, relative_path)
    }
}

pub struct ImportLookup {
    // Actually inverse of what it shows up as in the file
    // e.g., import java.util.Map;  =>  "Map" -> "java.util.Map"
    imports: HashMap<String, String>,
    package: String,
}

impl ImportLookup {
    pub fn new(package: String, imports: HashMap<String, String>) -> Self {
        ImportLookup { imports, package }
    }

    pub fn from_file(path: &str) -> Self {
        let content = std::fs::read_to_string(path).expect("Failed to read file for imports");
        Self::from_str(&content)
    }

    pub fn from_str(s: &str) -> Self {
        let mut imports = HashMap::new();
        let mut package = String::new();
        for line in s.lines() {
            if let Some(rest) = line.trim().strip_prefix("package ") {
                if !package.is_empty() {
                    panic!("Multiple package declarations found");
                }
                println!("Found package declaration: {}", rest);
                package = rest.strip_suffix(";").unwrap().to_string();
                continue;
            }

            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("import ") {
                let full = rest.strip_suffix(";").unwrap();
                let class_name = full.rsplit('.').next().unwrap();
                imports.insert(class_name.to_string(), full.to_string());
            }
        }

        if package.is_empty() {
            panic!("No package declaration found");
        }

        ImportLookup { imports, package }
    }

    pub fn to_absolute_path(&self, type_name: &str) -> String {
        if let Some(full_path) = self.imports.get(type_name) {
            full_path.clone()
        } else {
            format!("{}.{}", self.package, type_name)
        }
    }
}

fn java_path_to_file_path(java_path: &str) -> String {
    java_path.replace('.', "/")
}
