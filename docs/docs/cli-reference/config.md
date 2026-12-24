---
id: config
title: config
sidebar_position: 3
---

# ⚙️ `leetrs config`

Read or update the persistent configuration without editing `config.toml` manually.

## Set an option

```bash
leetrs config set editor code
leetrs config set language rust
leetrs config set show_description false
leetrs config set solutions_dir ~/leetcode
```

Supported `language` values are `rust`, `python3`, `pythondata`, `mysql`,
`postgresql`, and `javascript`. The `show_description` value must be `true` or
`false`.

## Display the current configuration

```bash
leetrs config get
```

The command prints the config file location followed by its current contents.

## List configurable options

```bash
leetrs config list
```

This lists every option that can be changed with `config set`.

## One-shot global overrides

The same settings can be changed while running another command:

```bash
leetrs --editor nvim --language python3 --show-description=true \
  --solutions-dir ~/leetcode tui
```

These flags apply only to the current invocation. Use `config set` when the
change should be saved to `config.toml`.
