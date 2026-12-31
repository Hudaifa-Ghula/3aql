# Diagnostics

## Codes

A code keeps its meaning between versions. C1xxx is reserved for compiler defects. E3004 was used for syntax that could not run yet, and E4008 for the earlier way of writing a `حرف`. Neither is given now.

| Code | Meaning | Reported at |
|---|---|---|
| E1001 | An operator does not work with this type | The operand, or the operator when two types do not match |
| E1002 | The value does not fit the type of the variable | The value |
| E1003 | Number too large | The number |
| E1004 | Unknown type, or a type that takes no element type | The type |
| E1005 | A value that may be absent, or `لاشيء`, where a value is needed | The value |
| E1006 | `والا` after a value that is always there | The value |
| E2001 | Unknown name | The name |
| E2002 | Name already declared, with the first declaration as the related place | The second declaration |
| E2003 | Change to a constant, with its declaration as the related place | The name |
| E3001 | Unexpected token | The token |
| E3002 | Closing words do not match the open block | The closing words |
| E3003 | Bracket never closed | The opening bracket |
| E3005 | No statement in the file | End of the file |
| E3006 | Chained comparison | The second operator |
| E3007 | Nesting or chain too long | Where the limit is passed |
| E3008 | Block never closed | The opening keyword |
| E3009 | `ناتج` outside a function | The keyword |
| E4001 | Unknown character | The character |
| E4002 | Hidden text-direction character | The character |
| E4003 | Not valid UTF-8 | The first bad bytes |
| E4004 | Text never closed | From the quote to the end of the line |
| E4005 | Unknown escape | The escape |
| E4006 | Unpaired brace in a text | The brace |
| E4007 | Letters attached to a number | The number and letters |
| E5001 | A variable used as a function, or a function used as a value | The name |
| E5002 | Missing argument | The function name |
| E5003 | Unknown, extra or misplaced argument | The argument or its name |
| E5004 | Argument given twice | The second one |
| E5005 | Wrong use of `مرجع` | The argument |
| E5006 | A way through the function gives no result | The function name, or a bare `ناتج` |
| E5007 | Result type must be written | The function name |
| E5008 | Wrong parameter or default value | The parameter or the default |
| E6001 | No property with this name, or not an object | The property name, or the whole path when it is written in the wrong order |
| E6002 | Private property used outside its class | The property name |
| E6003 | Class contains itself, or is too large | The type of the property |
| E6004 | Class without properties | The class name |
| E6005 | Another `القيمة` declared in an accessor | The name |
| E6006 | Change inside a property that has an accessor | The property name |
| R1001 | Result too large for `عدد` | The operator |
| R1002 | Division by zero | The operator |
| R1003 | Result too large for `عشري` | The operator |
| R1004 | Negative number of repetitions | The number |
| R1005 | Zero step | The step |
| R1006 | Calls nested too deeply | The function name |
| R2001 | No element with this index | The index |
| R3001 | Text does not have the form of the wanted type | The conversion or input |
| R3002 | Number out of range | The conversion or input |
| R3003 | End of input | The input |
| R3004 | Input is not UTF-8 | The input |
| R4001 | A property refused its first value | The construction |
| R4002 | `القيمة` read before it has a value | The name, or the call that receives it |
| T1001 | No usable C compiler | No position |
| T1002 | The C compiler failed | No position |
| T1003 | No temporary build folder | No position |
| T1004 | The built program could not be started | No position |
| T1005 | The executable could not be saved | No position |
| T1006 | The source file could not be read | No position |

After a syntax error the compiler continues at the next statement. Each line gives at most one E4xxx error. E1xxx, E2xxx, E3009, E5xxx and E6xxx appear only when the syntax is valid. A mistake in a value is not reported again where that value is used.

R1xxx to R4xxx errors come from the running program. It prints what it had already written, then the error on stderr, and exits with 1. They are not part of the JSON output.

## JSON

`aql check --json FILE` prints one array on one line, `[]` when there is no problem. The exit status is 0 for an empty array and 1 otherwise. A command-line mistake prints no JSON and exits with 2.

```json
{
  "code": "E3002",
  "severity": "error",
  "file": "main.aql",
  "range": {
    "start": { "offset": 20, "line": 4, "column": 1 },
    "end": { "offset": 37, "line": 4, "column": 10 }
  },
  "message": "...",
  "related": { "message": "...", "range": {} },
  "hint": "...",
  "replacement": { "range": {}, "text": "..." }
}
```

`range`, `related`, `hint` and `replacement` can be null. `offset` counts UTF-8 bytes from zero, including a byte order mark. `line` and `column` count from one, and columns count Unicode scalars. Ranges exclude their end. `replacement` is a safe edit: put `text` in place of `range`. Invisible characters are escaped as `\uXXXX`.
