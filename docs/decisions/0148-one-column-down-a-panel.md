# 0148 — One column down a panel

2027-01-02. The owner sent pictures of three tabs of an operation's panel and
said they look like a mess: hard to read, nothing lined up.

## What was wrong

Every section of a panel is a form of its own, and each form's label column was
as wide as its own longest label. So the fields started at a different place in
every section of one tab, and moved again with every tab. Fields were as wide as
their unit needed, so their right edges, and the × and ↺ after them, did not
line up either. A section began with a small grey word, in the grey of the
labels, 12 px under the row before. Notes were as large as the settings they
explain. The top line touched the window's hairline, and the scroll bar lay over
what it scrolled.

## Decided

The rules are in the widgets every form is made of (`camcraft_ui::widgets`), so
every panel, window and dialog has them, and nothing is set panel by panel.

- **One label column**, `LABEL_COLUMN`, in every form, whatever its labels: a
  panel's fields are one column down all its sections and tabs. A label too
  long for it takes two lines. In a form too narrow for it, it is a share of the
  width.
- **One field width**, `field::WIDTH`, with room for the longest units and a
  whole number's arrows; a dropdown in a row is no narrower. Two inputs in one
  row are each as wide as what they hold (`field::narrow`).
- **A section is set off** by a hairline across the panel with room either side
  of it, and its label is stronger than the labels under it. The first under a
  panel's tabs has the tabs' own line over it, and no other.
- **Notes are in the small size**, and one about a row goes under that row's
  field (`widgets::under_fields`), not across the panel.
- **A mark says nothing by moving**: the dot of a changed setting is in the gap
  between the columns.
- **The panel has margins**: clear of the top's hairline and of the scroll bar.
- **It starts wide enough for a row**, its label, its field and what is after it:
  496 px, and less in a small window, where the view keeps its share.
- **A row never makes its panel wider**: what has no room left in it goes under it.
  A panel that grew as a setting changed moved the view beside it.

## Weighed

- *A column as wide as the longest label showing.* The fields would line up
  within a tab and still jump from tab to tab.
- *Each section a card.* A frame round every section takes 26 px of a narrow
  panel's width, and a card in a card for the groups some sections hold.
