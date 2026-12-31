"""Explicit Parquet schemas for the history files, matching the Glue tables Athena reads.

Without these, pandas guesses each column's type from the day's data; on a quiet day (no
spectators, no rolls, no logged-in players) it writes a column typed `null`, and Athena then
fails on the whole day with HIVE_CANNOT_OPEN_SPLIT.

Keep in sync with the aws_glue_catalog_table resources in
terraform/modules/analytics_process/02_athena.tf. Fields not declared here (e.g. players'
connection_status) are kept with their own types; Athena ignores them.
"""

import pyarrow as pa

_DICE = pa.struct([('id', pa.string()), ('value', pa.int32()), ('is_death_dice', pa.bool_())])
_ROLL = pa.struct([('dice', pa.list_(_DICE)), ('perfect', pa.bool_())])
_PLAYER = pa.struct(
    [
        ('id', pa.string()),
        ('account_id', pa.string()),
        ('nickname', pa.string()),
        ('finished', pa.bool_()),
        ('win_counter', pa.int32()),
        ('outcome', pa.string()),
        ('rolls', pa.list_(_ROLL)),
    ]
)
_SPECTATOR = pa.struct([('id', pa.string()), ('account_id', pa.string()), ('nickname', pa.string())])

TABLE_TYPES = {
    'Game': {
        'meta_event_type': pa.string(),
        'modified_action': pa.string(),
        'modified_at': pa.string(),
        'modified_by': pa.string(),
        'id': pa.string(),
        'version': pa.int32(),
        'round_id': pa.int32(),
        'round_finished': pa.bool_(),
        'mr_eleven': pa.string(),
        'players': pa.list_(_PLAYER),
        'spectators': pa.list_(_SPECTATOR),
    },
    'Connection': {
        'date_id': pa.string(),
        'meta_event_type': pa.string(),
        'modified_action': pa.string(),
        'modified_at': pa.string(),
        'id': pa.string(),
        'account_id': pa.string(),
        'game_id': pa.string(),
        'version': pa.int32(),
        'nickname': pa.string(),
    },
}


def to_table(table_name: str, events: list[dict]) -> pa.Table:
    """The events as an Arrow table, with declared columns forced to the Glue types."""
    declared = TABLE_TYPES.get(table_name, {})
    inferred = pa.Table.from_pylist(events).schema
    schema = pa.schema([pa.field(f.name, _merge(declared.get(f.name), f.type)) for f in inferred])
    return pa.Table.from_pylist(events, schema=schema)


def _merge(declared, inferred):
    """Declared type where there is one, recursing into lists and structs; otherwise the inferred
    type, with `null` (nothing to infer from) stored as string rather than an untyped column."""
    if declared is None:
        return pa.string() if pa.types.is_null(inferred) else inferred
    if pa.types.is_list(declared):
        inner = inferred.value_type if pa.types.is_list(inferred) else pa.null()
        return pa.list_(_merge(declared.value_type, inner))
    if pa.types.is_struct(declared):
        inferred_fields = {f.name: f.type for f in inferred} if pa.types.is_struct(inferred) else {}
        fields = [pa.field(f.name, _merge(f.type, inferred_fields.get(f.name, pa.null()))) for f in declared]
        names = {f.name for f in declared}
        fields += [pa.field(n, _merge(None, t)) for n, t in inferred_fields.items() if n not in names]
        return pa.struct(fields)
    return declared
