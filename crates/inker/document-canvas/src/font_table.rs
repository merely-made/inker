use std::collections::HashMap;

use parley::FontData;

use crate::types::FontFaceId;

#[derive(Clone, Debug, Default)]
pub struct FontTable {
    faces: Vec<FontData>,
}

impl FontTable {
    pub fn get(&self, id: FontFaceId) -> Option<&FontData> {
        self.faces.get(id.0 as usize)
    }

    pub fn len(&self) -> usize {
        self.faces.len()
    }

    pub fn is_empty(&self) -> bool {
        self.faces.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = (FontFaceId, &FontData)> {
        self.faces
            .iter()
            .enumerate()
            .map(|(i, f)| (FontFaceId(i as u32), f))
    }
}

#[derive(Default)]
pub struct FontInterner {
    faces: Vec<FontData>,
    by_face: HashMap<(u64, u32), FontFaceId>,
}

impl FontInterner {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn intern(&mut self, font: &FontData) -> FontFaceId {
        let face_key = (font.data.id(), font.index);
        if let Some(&id) = self.by_face.get(&face_key) {
            return id;
        }
        let id = FontFaceId(self.faces.len() as u32);
        self.faces.push(font.clone());
        self.by_face.insert(face_key, id);
        id
    }

    pub fn into_table(self) -> FontTable {
        FontTable { faces: self.faces }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collection_faces_intern_separately_and_same_face_clones_dedup() {
        let first_face = FontData::new(vec![0_u8; 8].into(), 0);
        let second_face = FontData::new(first_face.data.clone(), 1);
        assert_eq!(first_face.data.id(), second_face.data.id());
        let mut interner = FontInterner::new();
        let first = interner.intern(&first_face);
        let second = interner.intern(&second_face);
        assert_ne!(
            first, second,
            "a collection index identifies a distinct face"
        );
        assert_eq!(interner.intern(&first_face.clone()), first);
        assert_eq!(interner.intern(&second_face.clone()), second);
        let table = interner.into_table();
        assert_eq!(table.len(), 2);
        assert_eq!(table.get(first).unwrap().index, 0);
        assert_eq!(table.get(second).unwrap().index, 1);
        assert_eq!(table.get(first).unwrap().data.id(), first_face.data.id());
        assert_eq!(table.get(second).unwrap().data.id(), first_face.data.id());
    }

    #[test]
    fn empty_table_get_is_none() {
        let table = FontInterner::new().into_table();
        assert!(table.is_empty());
        assert!(table.get(FontFaceId(0)).is_none());
    }
}
