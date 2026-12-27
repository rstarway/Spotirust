//! Recording credits from the signed-in session. Only the current panel
//! needs this metadata. It never becomes part of a library row or snapshot.
use librespot_core::{Session, SpotifyUri};
use librespot_protocol::extended_metadata::{
    BatchedEntityRequest, BatchedExtensionResponse, EntityRequest, ExtensionQuery,
};
use librespot_protocol::extension_kind::ExtensionKind;
use protobuf::{CodedInputStream, EnumOrUnknown};

use crate::api::models::ArtistRef;

const TYPE_URL: &str = "type.googleapis.com/spotify.contentagnostic.v2.CreditsTrait";
const MAX_ROWS: usize = 256;
const MAX_BYTES: usize = 256 * 1024;

#[derive(Clone, Debug)]
pub struct Credit {
    pub artist: ArtistRef,
    pub roles: Vec<String>,
}

/// One entry, including failed attempts. Scrolling and repainting cannot
/// trigger another request while the same song is visible.
#[derive(Default)]
pub(crate) struct PanelCredits {
    generation: u64,
    uri: String,
    rows: Option<std::sync::Arc<Vec<Credit>>>,
}

impl PanelCredits {
    pub fn requested(&self, uri: &str) -> bool {
        self.uri == uri
    }

    pub fn rows(&self, uri: &str) -> Option<&std::sync::Arc<Vec<Credit>>> {
        self.rows.as_ref().filter(|_| self.uri == uri)
    }

    pub fn clear(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.uri.clear();
        self.rows = None;
    }

    pub fn begin(&mut self, uri: &str) -> u64 {
        self.clear();
        self.uri.push_str(uri);
        self.generation
    }

    pub fn receive(&mut self, generation: u64, uri: &str, rows: Option<Vec<Credit>>) {
        if self.generation == generation && self.uri == uri {
            self.rows = rows.filter(|v| !v.is_empty()).map(std::sync::Arc::new);
        }
    }

    pub fn retry_missing(&mut self) {
        if self.rows.is_none() {
            self.clear();
        }
    }
}

pub(crate) async fn read(session: &Session, uri: &str) -> Option<Vec<Credit>> {
    let SpotifyUri::Track { id } = SpotifyUri::from_uri(uri).ok()? else {
        return None;
    };
    if id.to_base62() != uri.strip_prefix("spotify:track:")? {
        return None;
    }
    let mut request = BatchedEntityRequest::new();
    request.entity_request.push(EntityRequest {
        entity_uri: uri.to_owned(),
        query: vec![ExtensionQuery {
            extension_kind: EnumOrUnknown::new(ExtensionKind::CREDITS_V2_TRAIT),
            ..Default::default()
        }],
        ..Default::default()
    });
    let response = session
        .spclient()
        .get_extended_metadata(request)
        .await
        .ok()?;
    extract(response, uri)
}

fn extract(response: BatchedExtensionResponse, uri: &str) -> Option<Vec<Credit>> {
    for array in response.extended_metadata {
        if array.extension_kind.enum_value() != Ok(ExtensionKind::CREDITS_V2_TRAIT)
            || !matches!(array.header.provider_error_status, 0 | 200)
        {
            continue;
        }
        for data in array.extension_data {
            if data.entity_uri != uri || !matches!(data.header.status_code, 0 | 200) {
                continue;
            }
            let any = data.extension_data.as_ref()?;
            if any.type_url == TYPE_URL && any.value.len() <= MAX_BYTES {
                return parse(&any.value).ok().filter(|v| !v.is_empty());
            }
        }
    }
    None
}

// librespot names the extension but does not generate its payload type.
// CreditsTrait field 1 repeats (name, role, optional artist URI) messages.
fn parse(bytes: &[u8]) -> protobuf::Result<Vec<Credit>> {
    let mut input = CodedInputStream::from_bytes(bytes);
    let mut credits: Vec<Credit> = Vec::new();
    let mut rows = 0;
    while let Some(tag) = input.read_raw_tag_or_eof()? {
        if tag != 10 {
            protobuf::rt::skip_field_for_tag(tag, &mut input)?;
            continue;
        }
        rows += 1;
        if rows > MAX_ROWS {
            break;
        }
        let row = input.read_bytes()?;
        let mut fields = CodedInputStream::from_bytes(&row);
        let (mut name, mut role, mut uri) = (String::new(), String::new(), String::new());
        while let Some(tag) = fields.read_raw_tag_or_eof()? {
            match tag {
                10 => name = fields.read_string()?,
                18 => role = fields.read_string()?,
                26 => uri = fields.read_string()?,
                _ => protobuf::rt::skip_field_for_tag(tag, &mut fields)?,
            }
        }
        let (name, role) = (name.trim(), role.trim());
        if name.is_empty()
            || name.len() > 512
            || role.is_empty()
            || role.len() > 128
            || name.chars().chain(role.chars()).any(char::is_control)
        {
            continue;
        }
        let id = uri
            .strip_prefix("spotify:artist:")
            .filter(|s| s.len() == 22 && crate::link::is_id(s));
        // Two contributors with the same display name may be different people.
        if let Some(id) = id
            && let Some(person) = credits
                .iter_mut()
                .find(|c| c.artist.id.as_deref() == Some(id) && c.artist.name == name)
        {
            if !person.roles.iter().any(|r| r == role) {
                person.roles.push(role.to_owned());
            }
            continue;
        }
        credits.push(Credit {
            artist: ArtistRef {
                name: name.to_owned(),
                id: id.map(str::to_owned),
                uri: id.map(|_| uri.clone()),
            },
            roles: vec![role.to_owned()],
        });
    }
    Ok(credits)
}

#[cfg(test)]
mod tests {
    use super::*;
    use protobuf::CodedOutputStream;

    fn fixture(rows: &[(&str, &str, &str)]) -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut out = CodedOutputStream::vec(&mut bytes);
        out.write_string(2, "ignored").unwrap();
        for (name, role, uri) in rows {
            let mut row = Vec::new();
            {
                let mut fields = CodedOutputStream::vec(&mut row);
                fields.write_string(1, name).unwrap();
                fields.write_string(2, role).unwrap();
                fields.write_string(3, uri).unwrap();
                fields.write_uint32(7, 123).unwrap();
                fields.flush().unwrap();
            }
            out.write_bytes(1, &row).unwrap();
        }
        out.flush().unwrap();
        drop(out);
        bytes
    }

    #[test]
    fn credits_reject_other_tracks_types_failures_and_oversized_data() {
        use librespot_protocol::entity_extension_data::EntityExtensionData;
        use librespot_protocol::extended_metadata::EntityExtensionDataArray;
        let mut response = BatchedExtensionResponse::new();
        let mut array = EntityExtensionDataArray::new();
        array.extension_kind = EnumOrUnknown::new(ExtensionKind::CREDITS_V2_TRAIT);
        let mut data = EntityExtensionData::new();
        data.entity_uri = "spotify:track:one".into();
        let any = data.extension_data.mut_or_insert_default();
        any.type_url = TYPE_URL.into();
        any.value = fixture(&[("Alex", "Guitar", "")]);
        array.extension_data.push(data);
        response.extended_metadata.push(array);
        let read = |r| extract(r, "spotify:track:one");
        assert_eq!(read(response.clone()).unwrap()[0].artist.name, "Alex");
        assert!(extract(response.clone(), "spotify:track:two").is_none());
        let mut bad = response.clone();
        bad.extended_metadata[0]
            .header
            .mut_or_insert_default()
            .provider_error_status = 403;
        assert!(read(bad).is_none());
        let mut bad = response.clone();
        bad.extended_metadata[0].extension_data[0]
            .header
            .mut_or_insert_default()
            .status_code = 404;
        assert!(read(bad).is_none());
        let mut bad = response.clone();
        bad.extended_metadata[0].extension_data[0]
            .extension_data
            .mut_or_insert_default()
            .type_url
            .clear();
        assert!(read(bad).is_none());
        let any = response.extended_metadata[0].extension_data[0]
            .extension_data
            .mut_or_insert_default();
        any.value = fixture(&[("Name", "Guitar", ""); MAX_ROWS]);
        while any.value.len() <= MAX_BYTES {
            any.value.extend_from_within(..);
        }
        assert!(read(response).is_none());
    }

    #[test]
    fn credits_group_only_matching_artist_links_and_names() {
        let artist = "spotify:artist:0123456789012345678901";
        let bytes = fixture(&[
            ("A", "Composer", artist),
            ("A", "Guitar", artist),
            ("A", "Composer", artist),
            ("Alias", "Guitar", artist),
            ("A", "Producer", "spotify:user:someone"),
            ("A", "Vocals", ""),
            ("", "Vocals", artist),
            ("Anon", "  ", ""),
        ]);
        let items = parse(&bytes).unwrap();
        assert_eq!(items.len(), 4);
        assert_eq!(items[0].roles, ["Composer", "Guitar"]);
        assert_eq!(items[0].artist.uri.as_deref(), Some(artist));
        assert_eq!(items[1].artist.name, "Alias");
        assert!(
            items[2..]
                .iter()
                .all(|c| c.artist.uri.is_none() && c.artist.id.is_none())
        );
    }

    #[test]
    fn credits_bound_rows_and_reject_truncated_records() {
        assert!(parse(&[10, 12, 10, 9]).is_err());
        assert_eq!(
            parse(&fixture(&[("Name", "Guitar", ""); MAX_ROWS + 3]))
                .unwrap()
                .len(),
            MAX_ROWS
        );
    }
}
