# 0098 — How a control says it is on

**Status:** proposed, 2026-12-11, from the owner's words; built on branch
`control-states`, waiting on the owner seeing the pictures. No program
moves: this is the app's window only. · **Milestone:** after 0.23.0

## Question

The owner, 2026-12-11, of the Job panel's unit: "there are two buttons.
inch and mm. toggle back and forth. it's not obvious which one is on and
which is off. rethink button state visuals." And then: "the text of the
one that is off stands out more than the one that is on."

## What was so

A row of choices (millimetres or inches, Yes or No, climb or
conventional) was egui's selectable buttons side by side. The one chosen
had a fill of the accent at a quarter strength and its words in the
accent; the others had no fill and their words in the text's own colour.
That fill against the panel is a contrast of 1.3 to 1.9 in the bundled
themes, too little to see at a glance; and the chosen words, the accent on
the accent's tint, were always weaker than the others' words, the text on
the panel. Measured from the pixels of the states sheet (a row of two's
words against their own fill):

| Theme | chosen | the other |
|---|---|---|
| camcraft | 5.61 | 15.28 |
| catppuccin-latte | 2.83 | 6.29 |
| tokyo-night | 4.63 | 11.37 |
| rose-pine | 2.22 | 5.93 |

Worked out from their colours for the 23 bundled themes and the design
system's palette, the other's words were the stronger in all 24, by 1.9 to
5.8 times. Seen alone, a chosen
option looked like a button with a faint hover on it, and the one that
stood out was the one not chosen.

The same egui look was used by the window buttons of the top line (Tools,
Machines, Settings, Checks, Log), the job tabs, the tool picker's sources
and the options of every drop-down list. The boxes ticked were egui's
checkbox: the tick in the text's colour on a field's grey, ticked or not
the same box.

## What was decided

On is said by three things together, never by colour alone: a fill or an
edge in the accent, heavier words (SemiBold), and words that are the
strongest in the control. Off is quiet: no fill, words in a quieter grey.

- **A row of choices** is one thing: a sunken track with a hairline, as
  tall as a small control, the options flat in it. The one chosen is a
  piece filled with the accent, its words SemiBold in whichever of the
  page's colour and the text's reads on it. The others' words are a grey
  made quieter until they are at least a quarter weaker than the chosen's,
  and never under 3 to 1 against the track. Hovered or pressed, an option
  not chosen takes the same light shade a button does, far from the
  chosen's fill. Each is as wide as its heavier words, so choosing moves
  nothing.
- **A box** ticked is filled with the accent, the tick drawn in the words
  that read on it; not ticked, it is an empty field's frame.
- **A button that stays lit** while a window is open or a job shown
  (`ui::widgets::lit_button`): lit, it has the accent's tint and a hairline
  edge in the accent, its words SemiBold and the strongest; not, it has
  no frame and quiet words. The top line's window buttons, the job tabs,
  the tool picker's sources, the options of a drop-down list and the
  Display button over the view are drawn so.
- **A tab** showing keeps its accent underline and now has SemiBold words,
  room kept for them whichever shows.
- **A primary button's** words are whichever of the page's colour and the
  text's reads on the theme's accent, as the chosen piece's are.

The accent used for a fill is the theme's own where it stands out from the
track, the panel and a card by 3 to 1; where it does not (in rose-pine
and catppuccin-latte the accent is pale against a light page) it is pushed
toward the text's colour until it does. In the design system's own palette
the accent is used as it is and the words on it are the page's colour, as
its Switch and Checkbox draw them.

What decides these colours is in `ui::on`; what measures a contrast is in
`ui::contrast`, shared with a field's frame (`ui::field::look`).

## What holds it

- For every bundled theme and the design system's palette: the chosen
  piece's fill stands out from the track, the panel, a card and a
  secondary button's fill by 3 to 1; the chosen words read at 4.5 to 1 on
  it; the others' are at most four fifths as strong and at least 3 to 1;
  a lit button's words are likewise the stronger on the panel and on a
  card; the accent's fill is 2 to 1 apart from a secondary button's edge
  (`ui::on::tests`).
- A row of choices says which is chosen, a box whether it is ticked, a lit
  button and a tab whether it is on, to what reads the window
  (`ui::field::tests::every_control_says_whether_it_is_on`).
- The widest rows of choices in the app (a pass's direction, the 3D
  spiral's way, a contour's side, the holder's mode) fit the properties
  panel as it opens, beside their label, no piece over another
  (`the_widest_rows_of_choices_fit_the_panel`).
- `clippy.toml` refuses egui's `selectable_label`, `selectable_value`,
  `Button::selectable` and `Button::selected` outside `ui::`, naming the
  shared control to use.
- The UI picture `control_states` draws every shared control in every
  state, in four themes, and prints the chosen and other words' contrast
  from the pixels.

## What was left as it was

- **egui's menus** (the top line's menus, a row's right-click menu): a
  menu item is an action, not a state, and egui draws the menu.
- **The lists of tools and machines, the tree and the tool tables** keep
  the selected row's tint and 2 px accent edge
  (`ui::widgets::list_row_background`): a row picked from many, its words
  the text's own on a light tint, which passes the rule as it is.
- **Links and the view's caption**, frameless buttons: actions, with no on.

## Rejected

- **A solid accent fill with the others' words in the third text grey**,
  the design system's tab colours: in several bundled themes the third grey
  is bright, and the others' words still stood out more.
- **Colour alone**, the chosen in the accent and nothing else: unreadable
  to a person who does not see the accent as a colour apart, and the
  owner's complaint.
- **A raised piece with a shadow**: the app draws no shadows elsewhere, and
  a shadow is lost in a light theme.
