; Highlights for the built-in Rust language of the Chassis code editor.
;
; Captures name the editor's highlight kinds: @keyword, @string, @number, @comment, @function,
; and @type. Where captures overlap, the innermost node wins, and for the same node the pattern
; written first. Method calls, variables, and punctuation stay plain, as in the mockup
; (docs/mockups/11.5-1.png).

; Comments
(line_comment) @comment
(block_comment) @comment

; Strings and characters
(string_literal) @string
(raw_string_literal) @string
(char_literal) @string

; Numbers
(integer_literal) @number
(float_literal) @number

; Function names where they are defined
(function_item name: (identifier) @function)
(function_signature_item name: (identifier) @function)
(macro_definition name: (identifier) @function)

; Types
(type_identifier) @type
(primitive_type) @type

; Keywords
[
  "as" "async" "await" "break" "const" "continue" "default" "dyn" "else" "enum" "extern"
  "fn" "for" "if" "impl" "in" "let" "loop" "macro_rules!" "match" "mod" "move" "pub"
  "ref" "return" "static" "struct" "trait" "type" "union" "unsafe" "use" "where" "while"
  "yield"
] @keyword
(crate) @keyword
(self) @keyword
(super) @keyword
(mutable_specifier) @keyword
(boolean_literal) @keyword
