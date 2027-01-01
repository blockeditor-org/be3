# An edit made inside others' unsealed text

Depends on: none.

Set aside until the user picks it up.

What no seal holds yet is in no commit. An edit is
kept with the commit its positions are counted from (`OpenEdits::positions`), and given again after a
stop it is carried from that commit. One typed inside text others added since, not yet numbered when its
device stopped, and given again after the order restarted, names what the device can no longer read: it
is dropped, and its editor is told so (`STALE_EDIT` in be-sdk-type-guest's replica.rs;
`edits_kept_across_a_stop_land_where_they_were_made_though_the_order_restarted_since` has the case).
Either closes it:

- the device keeps, with such an edit, the text around the place it was made, and finds that again;
- the device keeps the content the edit was made on until the edit is numbered.

So is an edit typed beside sealed text, when one the device typed there before was numbered and never
sealed: its anchor is found, but `Sequence::can_insert` (be-lib-sequence) takes only the client's next
offset. Carrying an insert by its anchor alone would save it.
