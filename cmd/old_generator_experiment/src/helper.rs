use std::{collections::HashMap, rc::Rc};

use crate::java_parsers::{JavaPath, extract_class_or_record_block};

pub struct Helper {
    decompiled_path: String,
}

impl Helper {
    pub fn new(decompiled_path: String) -> Self {
        let decompiled_path = decompiled_path.trim_end_matches('/').to_string();
        Self { decompiled_path }
    }

    pub fn get_java_file_path(&self, java_path: &JavaPath) -> String {
        let path = java_path.file_path();
        format!("{}/{}", self.decompiled_path, path)
    }

    pub fn get_file_path(&self, relative_path: &str) -> String {
        format!("{}/{}", self.decompiled_path, relative_path)
    }

    pub fn get_class(self: &Rc<Self>, java_path: &JavaPath) -> ClassContext {
        let file_path = self.get_java_file_path(java_path);
        let inner_class_path = java_path.classes();

        let file = std::fs::read_to_string(&file_path)
            .unwrap_or_else(|_| panic!("Failed to read Java file: {}", file_path));

        let imports = ImportLookup::from_file(&file_path);
        let class_block = extract_class_or_record_block(&file, inner_class_path.last().map(|v| *v));

        ClassContext {
            imports,
            helper: self.clone(),
            path: java_path.clone(),
            block: class_block.to_string(),
        }
    }
}

pub struct ClassContext {
    pub imports: ImportLookup,
    pub helper: Rc<Helper>,
    // We only support single parent class for now, i don't think any deeper nesting is used so its good enough
    pub path: JavaPath,
    pub block: String,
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

    pub fn to_absolute_path(&self, type_name: &str) -> JavaPath {
        if let Some(full_path) = self.imports.get(type_name) {
            JavaPath(full_path.clone())
        } else {
            JavaPath(format!("{}.{}", self.package, type_name))
        }
    }

    pub fn lookup(&self, type_name: &str) -> Option<String> {
        self.imports.get(type_name).cloned()
    }
}

fn java_path_to_file_path(java_path: &str) -> String {
    java_path.replace('.', "/")
}
