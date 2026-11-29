# Cheats (F8) and mods

## The F8 cheats menu

Press **F8** in the game. While the menu is open, the game gets no keyboard. Press F8 again or Esc to close it.

### Finding a value: money, health, ammunition

1. On **KIND OF VALUE**, Left/Right picks **WHOLE NUMBER** (money, ammunition) or **DECIMAL** (health,
   armour).
2. Type the value the game shows with the digits on the top row (the keypad marks problems), then press
   **Enter**. The menu searches the game's memory and shows how many places hold it.
3. Back in the game, change the value: spend money, take a hit. Open F8, type the new value, Enter. Do it
   again until a few places are left. If you can't read the exact value, use **SEARCH AGAIN: CHANGED /
   UNCHANGED / WENT UP / WENT DOWN**.
4. With 8 places or fewer, each one is listed. **Enter** on a place keeps it.

### Using a kept value

- **Enter**: sets the kept value to the number you typed (money, for example).
- **Left/Right**: freezes it. It is written again every frame, so infinite health or infinite ammunition.
  With a number typed, it freezes at that number.
- **Delete**: forgets the kept value.

Places change each time the game starts. Search again in each game.

## Mods

A mod is a DLL in the **mods** folder beside victory.exe (`%LOCALAPPDATA%\VIctory\app\mods` for the
launcher's game). `VICTORY_MODS_DIR` names another folder; `VICTORY_MODS=0` loads none. Every DLL there is
loaded before the game starts, and its lines appear at the end of the F8 menu.

**A mod is someone else's code running inside the game, with your account's rights.** Only put in DLLs
whose source you trust.

### Writing one

Export this from a DLL (C ABI):

```c
int victory_mod_init(const VictoryModApi *api);   /* 0: loaded */

typedef struct {
    uint32_t version;                 /* 1; grows when fields are added at the end */
    uintptr_t image_base, image_size; /* the game's executable in memory */
    bool (*read)(uintptr_t at, uint8_t *out, size_t len);        /* false: not readable */
    bool (*write)(uintptr_t at, const uint8_t *data, size_t len);
    void (*log)(const char *line);                              /* into the session log */
    void (*add_switch)(const char *name, void (*f)(bool on, void *user), void *user);
    void (*add_action)(const char *name, void (*f)(void *user), void *user);
    void (*on_frame)(void (*f)(void *user), void *user);        /* every frame */
} VictoryModApi;
```

Strings are UTF-8 and copied. The F8 menu shows names in capitals, up to 28 characters. Calls to `f`
come on the thread that presents frames: keep them short.

`mods/hello-mod` is a complete example in Rust. Build it with `cargo build --release`, then copy
`target/release/hello_mod.dll` into the mods folder.
