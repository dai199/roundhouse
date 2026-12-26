//! `config.active_record.belongs_to_required_by_default = false` (or no `load_defaults`): a `belongs_to` that writes
//! neither `optional:` nor `required:` is optional. Every one was required, so a record Rails saves without its parent
//! failed with "must exist".

use crate::app::App;
use crate::dialect::{Association, ModelBodyItem};

pub(super) fn apply(app: &mut App, required: bool) {
    if required {
        return;
    }
    for item in app.models.iter_mut().flat_map(|m| &mut m.body) {
        if let ModelBodyItem::Association { assoc: Association::BelongsTo { optional, optional_unwritten: true, .. }, .. } = item {
            *optional = true;
        }
    }
}
