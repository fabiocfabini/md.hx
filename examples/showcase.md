---
title: front matter is hidden
---

# md.hx showcase

A tour of what the preview renders. **Bold**, *italic*, ~~strike~~, `inline code`, <kbd>Ctrl</kbd>+<kbd>C</kbd>,
an autolink https://github.com and a footnote[^1].

> [!NOTE]
> GitHub-style alerts work.

> [!WARNING]
> So do warnings.

## Table

| Feature | Status | Notes |
|:--------|:------:|------:|
| Tables  | ✅ | aligned |
| Tasks   | ✅ | `- [x]` |
| Math    | ✅ | KaTeX |

## Tasks

- [x] render GFM
- [ ] world domination
  - [x] nested item

## Code

```rust {hl_lines=[2]}
fn main() {
    let greeting = "hello"; // highlighted line
    println!("{greeting}, world");
}
```

```python
def fib(n):
    a, b = 0, 1
    for _ in range(n):
        a, b = b, a + b
    return a
```

```
plain block without a language
second line
```

## Math

Inline $e^{i\pi} + 1 = 0$, and display:

$$
\int_0^\infty e^{-x^2}\,dx = \frac{\sqrt{\pi}}{2}
$$

## Mermaid

```mermaid
flowchart LR
  A[Helix] -- save --> B(md-hx-server)
  B -- SSE --> C{{Browser}}
```

## Graphviz

```dot
digraph G { rankdir=LR; node [shape=box]; md -> html -> browser; md -> svg [label="dot"]; }
```

## Images

![logo](assets/logo.svg) ![pattern](assets/pattern.png)

<img src="assets/logo.svg" width="48" alt="sized with HTML">

## Video

![a clip](assets/clip.mp4)

<video src="assets/clip.mp4" controls width="320"></video>

<details>
<summary>Collapsible section</summary>

Hidden content with a [relative link](../README.md).

</details>

[^1]: The footnote text.
