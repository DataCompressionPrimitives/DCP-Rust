//! Utah teapot OBJ fixture loader.

use dcp::{DcpError, Result};

#[derive(Clone, Debug)]
pub struct Mesh {
    pub vertices: Vec<[f64; 3]>,
    pub faces: Vec<[i32; 3]>,
    pub face_count: i32,
}

pub struct TeapotObj;

impl TeapotObj {
    pub fn load() -> Result<Mesh> {
        let path = crate::common::fixture_path("public/model/teapot.obj");
        let text = std::fs::read_to_string(path)?;
        Self::parse(&text)
    }

    pub fn parse(text: &str) -> Result<Mesh> {
        let mut vertices: Vec<[f64; 3]> = Vec::new();
        let mut faces: Vec<[i32; 3]> = Vec::new();
        let mut face_count: i32 = 0;
        for line in text.lines() {
            if line.starts_with("v ") {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() < 4 {
                    return Err(DcpError::invalid_argument("Invalid teapot vertex line."));
                }
                let x = parse_coordinate(parts[1])?;
                let y = parse_coordinate(parts[2])?;
                let z = parse_coordinate(parts[3])?;
                vertices.push([x, y, z]);
            } else if line.starts_with("f ") {
                face_count += 1;
                let tokens: Vec<&str> = line.split_whitespace().collect();
                let mut polygon: Vec<i32> = Vec::with_capacity(tokens.len().saturating_sub(1));
                for token in tokens.iter().skip(1) {
                    let vertex_token = token.split('/').next().unwrap_or("");
                    let parsed = vertex_token.parse::<i32>().map_err(|_| {
                        DcpError::invalid_argument(format!(
                            "Invalid teapot face vertex: {vertex_token}"
                        ))
                    })?;
                    let vertex = if parsed < 0 {
                        vertices.len() as i32 + parsed
                    } else {
                        parsed - 1
                    };
                    if vertex < 0 || vertex >= vertices.len() as i32 {
                        return Err(DcpError::invalid_argument(format!(
                            "Invalid teapot face vertex: {vertex_token}"
                        )));
                    }
                    polygon.push(vertex);
                }
                for index in 1..polygon.len().saturating_sub(1) {
                    faces.push([polygon[0], polygon[index], polygon[index + 1]]);
                }
            }
        }
        Ok(Mesh {
            vertices,
            faces,
            face_count,
        })
    }
}

fn parse_coordinate(token: &str) -> Result<f64> {
    token
        .parse::<f64>()
        .map_err(|_| DcpError::invalid_argument(format!("Invalid teapot coordinate: {token}")))
}
