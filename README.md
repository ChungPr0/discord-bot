<div align="center">

# Discord Bot

<p>
  <img src="https://img.shields.io/badge/Version-v2.4.2-10B981?style=for-the-badge" alt="Version"/>
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/Rust-Edition_2024-DEA584?style=for-the-badge&logo=rust&logoColor=black" alt="Rust"/></a>
  <a href="https://github.com/serenity-rs/serenity"><img src="https://img.shields.io/badge/Serenity-0.12-5865F2?style=for-the-badge&logo=discord&logoColor=white" alt="Serenity"/></a>
  <a href="https://tokio.rs/"><img src="https://img.shields.io/badge/Tokio-1.44-000000?style=for-the-badge&logo=rust&logoColor=white" alt="Tokio"/></a>
  <a href="https://www.sqlite.org/"><img src="https://img.shields.io/badge/SQLite-WAL-003B57?style=for-the-badge&logo=sqlite&logoColor=white" alt="SQLite"/></a>
  <a href="https://www.docker.com/"><img src="https://img.shields.io/badge/Docker-Ready-2496ED?style=for-the-badge&logo=docker&logoColor=white" alt="Docker"/></a>
</p>

<p>
  <strong>English</strong> · <a href="README.vi.md">Tiếng Việt</a>
</p>

</div>

---

## Command Guide

### General

| Command | Permission | Description |
| :--- | :--- | :--- |
| `/help` | Everyone | Show available commands |
| `/ping` | Everyone | Check API latency, uptime, and RAM usage |
| `/server` | Everyone | View server statistics and overview |
| `/userinfo [member]` | Everyone | View member profile and original avatar |

### Temporary Voice Rooms

| Command | Permission | Description |
| :--- | :--- | :--- |
| `/voice info` | Member in room | View current voice room status |
| `/voice claim` | Member in room | Claim ownership after the previous owner leaves |
| `/voice lock` | Room owner | Lock the voice room |
| `/voice unlock` | Room owner | Unlock the voice room |
| `/voice hide` | Room owner | Hide the voice room from the channel list |
| `/voice show` | Room owner | Make the voice room visible to everyone |
| `/voice limit <count>` | Room owner | Set user limit, use `0` for unlimited |
| `/voice rename <name>` | Room owner | Rename the voice room |

### Server Config

| Command | Permission | Description |
| :--- | :--- | :--- |
| `/config view` | Manage Server | View all current server settings |
| `/config language <lang> [reset_templates]` | Manage Server | Switch bot language between `en` and `vi` |
| `/config channels` | Manage Server | Set `welcome`, `farewell`, `boost`, `roles` channels |
| `/config room-name <format>` | Manage Server | Set default voice room name format with `{name}` and/or `{number}` |
| `/config toggle <feature> <enabled>` | Manage Server | Enable or disable `welcome`, `welcome_dm`, `farewell`, `boost` |
| `/config clear <setting>` | Manage Server | Clear a saved channel setting or reset the default room naming format (`room_name`) |

### Join-to-Create Hubs

| Command | Permission | Description |
| :--- | :--- | :--- |
| `/jtc add [channel] [trigger_name] [category] [name_template] [limit] [locked] [hidden]` | Manage Server | Bind an existing voice channel or auto-create a new JTC hub with custom category, naming format (`{name}`, `{number}`), default user limit, and lock/hide state |
| `/jtc edit <channel> [category] [clear_category] [name_template] [clear_name_template] [limit] [locked] [hidden]` | Manage Server | Update settings of an existing JTC hub or reset its category/format back to defaults |
| `/jtc remove <channel> [delete_channel]` | Manage Server | Unregister a JTC hub (optionally delete the Discord voice channel as well) |
| `/jtc list` | Manage Server | List all configured JTC hubs (up to 25 per server) and active room counts |
| `/jtc clear` | Manage Server | Remove all JTC hub configurations in this server |

### Role Selection

| Command | Permission | Description |
| :--- | :--- | :--- |
| `/roles panel [channel] [mode]` | Manage Roles | Post a role panel using `reactions` or `buttons` |
| `/roles add <role> <emoji> [label] [button_label] [message_id] [channel]` | Manage Roles | Bind an emoji to a role on a panel or message |
| `/roles remove [role] [emoji] [message_id]` | Manage Roles | Remove a role or emoji binding |
| `/roles list` | Manage Roles | List all active emoji-to-role bindings |
| `/roles clear [message_id]` | Manage Roles | Clear bindings on one message or the entire server |

### Emoji Registry

| Command | Permission | Description |
| :--- | :--- | :--- |
| `/emoji list` | Manage Server | List built-in and custom `{emoji_name}` tokens |
| `/emoji set <name> <emoji>` | Manage Server | Create or update an `{emoji_name}` token |
| `/emoji remove <name>` | Manage Server | Delete a custom emoji or restore a built-in default |
| `/emoji reset` | Manage Server | Restore all emojis to defaults |

### Templates

| Command | Permission | Description |
| :--- | :--- | :--- |
| `/template edit <type>` | Manage Server | Open modal editor for text, hex color, and banner URL |
| `/template button <type> <label>` | Manage Server | Update jump button label on welcome cards |
| `/template preview <type>` | Manage Server | Preview a template live (including `jtc` voice room panel) |
| `/template variables` | Manage Server | List dynamic placeholders and `{emoji_name}` tokens |
| `/template reset <type>` | Manage Server | Reset one or all templates to defaults |

---

## Highlights (Components V2 UI)

- **Silent JTC Control Panel:** Voice room panels and auto-transfer notices are sent with `@silent` (`SUPPRESS_NOTIFICATIONS`) and suppressed pings, displaying inline **Lock/Unlock** and **Hide/Show** buttons inside the `Container` card with the remaining 6 controls (`Rename`, `Limit`, `Permit` / `Kick`, `Transfer`, `Claim`) neatly grouped underneath.
- **Inline Role Selection Panel (`/roles panel mode:buttons`):** Each role row features a side-by-side toggle button inside the `Container` (automatically falling back to bottom button rows above 10–11 roles to stay within Discord's 40-component limit, supporting up to 25 roles).
- **Modern Cards:** `Welcome`, `Welcome DM`, and `/userinfo` use Components V2 `Container` layouts with rounded thumbnails and inline link buttons.
