// Julia's Launcher: the save library. Every save the game shows in its menu is one container of the title's save folder
// (data\7952987A\saves\<user>\<title>\SARCnnnn~<hash>, its number the slot in the menu). The library keeps any number of
// them (%LOCALAPPDATA%\VIctory\save-library\<id>\: the container and info.txt), named by the player; the player ticks
// which are in the game (one per slot: two of the same slot cannot both be there) and may pick one for the next game
// (put in and made the newest). Before a game the ticked ones are put in place, after a zip of the save folder
// (save-backups, the last 10 kept) and after every container not in the library yet is added to it: nothing is ever
// lost. After a game what the game saved goes back to its entry (a new slot becomes a new entry). The player's profile
// and settings containers are left alone. With an empty library nothing is done at all.
using System;
using System.Collections.Generic;
using System.Drawing;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Windows.Forms;

namespace VIctoryLauncher
{
    class SaveEntry
    {
        public string Id, Dir, Name = "", Slot = "", Container = "";
        public DateTime Saved;
        public bool InGame, Next;

        public string ContainerDir { get { return Path.Combine(Dir, Container); } }

        public void Write()
        {
            File.WriteAllLines(Path.Combine(Dir, "info.txt"), new[] {
                "name=" + Name.Replace("\r", " ").Replace("\n", " "), "slot=" + Slot, "container=" + Container,
                "saved=" + Saved.ToString("o"), "in_game=" + (InGame ? "1" : "0"), "next=" + (Next ? "1" : "0") });
        }

        public static SaveEntry Read(string dir)
        {
            var info = Path.Combine(dir, "info.txt");
            if (!File.Exists(info)) return null;
            var e = new SaveEntry { Id = Path.GetFileName(dir), Dir = dir };
            foreach (var line in File.ReadAllLines(info))
            {
                int i = line.IndexOf('=');
                if (i <= 0) continue;
                var k = line.Substring(0, i); var v = line.Substring(i + 1);
                if (k == "name") e.Name = v;
                else if (k == "slot") e.Slot = v;
                else if (k == "container") e.Container = v;
                else if (k == "saved") DateTime.TryParse(v, null, System.Globalization.DateTimeStyles.RoundtripKind, out e.Saved);
                else if (k == "in_game") e.InGame = v == "1";
                else if (k == "next") e.Next = v == "1";
            }
            return string.IsNullOrEmpty(e.Container) || !Directory.Exists(e.ContainerDir) ? null : e;
        }
    }

    partial class LauncherForm
    {
        string SaveLibraryDir { get { return Path.Combine(Path.GetDirectoryName(dataRoot), "save-library"); } }

        // The folder that holds the title's containers (the one with the SARC* folders), or null.
        string GameSaveUserDir()
        {
            try
            {
                if (!Directory.Exists(SavesDir)) return null;
                foreach (var d in Directory.GetDirectories(SavesDir, "*", SearchOption.AllDirectories))
                    if (Directory.GetDirectories(d, "SARC*").Length > 0 || Directory.GetDirectories(d, "Player~*").Length > 0) return d;
            }
            catch (Exception) { }
            return null;
        }

        static string SlotOf(string container) { int i = container.IndexOf('~'); return i > 0 ? container.Substring(0, i) : container; }

        List<SaveEntry> LoadLibrary()
        {
            var list = new List<SaveEntry>();
            try
            {
                if (Directory.Exists(SaveLibraryDir))
                    foreach (var d in Directory.GetDirectories(SaveLibraryDir)) { var e = SaveEntry.Read(d); if (e != null) list.Add(e); }
            }
            catch (Exception) { }
            return list.OrderBy(e => e.Slot, StringComparer.Ordinal).ThenByDescending(e => e.Saved).ToList();
        }

        static DateTime NewestWrite(string dir)
        {
            try { return Directory.GetFiles(dir, "*", SearchOption.AllDirectories).Select(File.GetLastWriteTime).DefaultIfEmpty(DateTime.MinValue).Max(); }
            catch (Exception) { return DateTime.MinValue; }
        }

        static bool SameTree(string a, string b)
        {
            try
            {
                if (!Directory.Exists(a) || !Directory.Exists(b)) return false;
                var fa = Directory.GetFiles(a, "*", SearchOption.AllDirectories).Select(f => f.Substring(a.Length)).OrderBy(f => f, StringComparer.OrdinalIgnoreCase).ToList();
                var fb = Directory.GetFiles(b, "*", SearchOption.AllDirectories).Select(f => f.Substring(b.Length)).OrderBy(f => f, StringComparer.OrdinalIgnoreCase).ToList();
                if (!fa.SequenceEqual(fb, StringComparer.OrdinalIgnoreCase)) return false;
                return fa.All(f => File.ReadAllBytes(a + f).SequenceEqual(File.ReadAllBytes(b + f)));
            }
            catch (Exception) { return false; }
        }

        static void CopyTree(string from, string to)
        {
            if (Directory.Exists(to)) Directory.Delete(to, true);
            Directory.CreateDirectory(to);
            foreach (var d in Directory.GetDirectories(from, "*", SearchOption.AllDirectories)) Directory.CreateDirectory(to + d.Substring(from.Length));
            foreach (var f in Directory.GetFiles(from, "*", SearchOption.AllDirectories)) File.Copy(f, to + f.Substring(from.Length), true);
        }

        // A container of the game into the library as a new entry.
        SaveEntry AddToLibrary(string containerDir, string name, bool inGame)
        {
            var id = DateTime.Now.ToString("yyyyMMdd-HHmmss") + "-" + Guid.NewGuid().ToString("N").Substring(0, 6);
            var container = Path.GetFileName(containerDir);
            var e = new SaveEntry { Id = id, Dir = Path.Combine(SaveLibraryDir, id), Container = container, Slot = SlotOf(container), Name = name, Saved = NewestWrite(containerDir), InGame = inGame };
            CopyTree(containerDir, e.ContainerDir);
            e.Write();
            return e;
        }

        // Every container in the game that no entry holds as it is: added (named after its slot and date).
        int TakeInGameSaves(List<SaveEntry> library)
        {
            var user = GameSaveUserDir();
            if (user == null) return 0;
            int added = 0;
            foreach (var c in Directory.GetDirectories(user, "SARC*"))
            {
                var name = Path.GetFileName(c);
                if (library.Any(e => e.Container == name && SameTree(e.ContainerDir, c))) continue;
                var inGameEntry = library.FirstOrDefault(e => e.Container == name && e.InGame);
                // The ticked entry of that slot takes what the game wrote; otherwise a new entry.
                if (inGameEntry != null) { CopyTree(c, inGameEntry.ContainerDir); inGameEntry.Saved = NewestWrite(c); inGameEntry.Write(); }
                else
                {
                    var e = AddToLibrary(c, L("Slot ", "Slot ", "Emplacement ") + SlotOf(name).Replace("SARC", "") + " · " + NewestWrite(c).ToString("dd/MM HH:mm"), !library.Any(x => x.Slot == SlotOf(name) && x.InGame));
                    library.Add(e);
                }
                added++;
            }
            return added;
        }

        void BackupSaves()
        {
            try
            {
                if (!Directory.Exists(SavesDir)) return;
                Directory.CreateDirectory(SaveBackups);
                var zip = Path.Combine(SaveBackups, "library-" + DateTime.Now.ToString("yyyyMMdd-HHmmss") + ".zip");
                ZipFile.CreateFromDirectory(SavesDir, zip);
                foreach (var old in Directory.GetFiles(SaveBackups, "library-*.zip").OrderByDescending(f => f).Skip(10)) File.Delete(old);
            }
            catch (Exception) { }
        }

        // Before a game: the ticked entries in the game, the others out (each in the library first).
        void SaveLibraryBeforeGame()
        {
            try
            {
                var library = LoadLibrary();
                if (library.Count == 0) return;
                var user = GameSaveUserDir();
                if (user == null) return;
                BackupSaves();
                TakeInGameSaves(library);
                var wanted = library.Where(e => e.InGame).ToList();
                foreach (var c in Directory.GetDirectories(user, "SARC*"))
                    if (!wanted.Any(e => e.Container == Path.GetFileName(c))) Directory.Delete(c, true);
                foreach (var e in wanted)
                {
                    var target = Path.Combine(user, e.Container);
                    if (!SameTree(e.ContainerDir, target)) CopyTree(e.ContainerDir, target);
                    // The one for the next game: the newest of them.
                    if (e.Next)
                        foreach (var f in Directory.GetFiles(target, "*", SearchOption.AllDirectories)) File.SetLastWriteTime(f, DateTime.Now);
                }
                SafeLog(L("Saves in the game: ", "Saves no jogo: ", "Sauvegardes dans le jeu : ") + string.Join(", ", wanted.Select(e => e.Name).ToArray()));
            }
            catch (Exception ex) { SafeLog(L("Save library: ", "Biblioteca de saves: ", "Bibliothèque : ") + ex.Message); }
        }

        // After a game: what it saved back into the library.
        void SaveLibraryAfterGame()
        {
            try
            {
                var library = LoadLibrary();
                if (library.Count == 0) return;
                int n = TakeInGameSaves(library);
                if (n > 0) SafeLog(L("Save library: ", "Biblioteca de saves: ", "Bibliothèque : ") + n + L(" save(s) kept from this game.", " save(s) guardado(s) deste jogo.", " sauvegarde(s) gardée(s) de cette partie."));
                if (libraryView != null) BeginInvoke(new Action(FillLibraryView));
            }
            catch (Exception) { }
        }

        ListView libraryView;
        bool libraryFilling;

        void FillLibraryView()
        {
            if (libraryView == null) return;
            libraryFilling = true;
            libraryView.BeginUpdate();
            libraryView.Items.Clear();
            foreach (var e in LoadLibrary())
            {
                var item = new ListViewItem(new[] { e.Name, e.Slot.Replace("SARC", ""), e.Saved == DateTime.MinValue ? "-" : e.Saved.ToString("dd/MM/yyyy HH:mm"), e.Next ? L("next game", "proximo jogo", "prochaine partie") : "" })
                { Checked = e.InGame, Tag = e };
                libraryView.Items.Add(item);
            }
            libraryView.EndUpdate();
            libraryFilling = false;
        }

        SaveEntry PickedEntry()
        {
            if (libraryView == null || libraryView.SelectedItems.Count == 0)
            {
                MessageBox.Show(this, L("Pick a save in the list first.", "Escolhe primeiro um save na lista.", "Choisis d'abord une sauvegarde dans la liste."), "Julia's Launcher");
                return null;
            }
            return (SaveEntry)libraryView.SelectedItems[0].Tag;
        }

        bool GameRunningNow() { try { return State() == GameState.Running; } catch (Exception) { return false; } }

        // The section under "Game saves" on the Hardware & ID page; returns the y below it.
        int SaveLibrarySection(Control page, int X, int y, int W)
        {
            page.Controls.Add(new Heading(L("Save library", "Biblioteca de saves", "Bibliothèque de sauvegardes")) { Location = new Point(X, y), Width = W });
            y += 34;
            var card = new RoundCard { Location = new Point(X, y), Width = W };
            int cy = 16;
            var intro = Kit.Text(L("Keep as many saves as you like. Tick the ones that appear in the game (one per slot); \"Use next game\" puts that one in and makes it the newest. Before each game your saves are backed up, and after it what you saved comes back here.",
                "Guarda os saves que quiseres. Marca os que aparecem no jogo (um por slot); \"Usar no proximo jogo\" poe esse no jogo e torna-o o mais recente. Antes de cada jogo os teus saves sao copiados, e depois o que gravaste volta para aqui.",
                "Garde autant de sauvegardes que tu veux. Coche celles qui apparaissent dans le jeu (une par emplacement) ; « Utiliser à la prochaine partie » met celle-ci et en fait la plus récente. Avant chaque partie tes sauvegardes sont copiées, et après ce que tu as sauvegardé revient ici."),
                Theme.Ui(9.25f), Theme.Soft, Theme.Card, 20, cy, W - 40);
            card.Controls.Add(intro);
            cy += intro.Height + 10;
            libraryView = new ListView { Location = new Point(20, cy), Size = new Size(W - 40, 190), View = View.Details, CheckBoxes = true, FullRowSelect = true, HideSelection = false,
                BackColor = Theme.Card, ForeColor = Theme.Text, BorderStyle = BorderStyle.FixedSingle, Font = Theme.Ui(9.25f), MultiSelect = false };
            libraryView.Columns.Add(L("Name", "Nome", "Nom"), W - 40 - 380);
            libraryView.Columns.Add(L("Slot", "Slot", "Empl."), 70);
            libraryView.Columns.Add(L("Saved", "Gravado", "Sauvegardé"), 150);
            libraryView.Columns.Add("", 150);
            // The header in the theme's colours (Windows draws it white).
            libraryView.OwnerDraw = true;
            libraryView.DrawColumnHeader += (s, e) => {
                using (var back = new SolidBrush(Theme.Back)) e.Graphics.FillRectangle(back, e.Bounds);
                TextRenderer.DrawText(e.Graphics, e.Header.Text, Theme.UiBold(9f), new Rectangle(e.Bounds.X + 6, e.Bounds.Y, e.Bounds.Width - 6, e.Bounds.Height), Theme.Dim, TextFormatFlags.VerticalCenter | TextFormatFlags.Left);
            };
            libraryView.DrawItem += (s, e) => { e.DrawDefault = true; };
            libraryView.DrawSubItem += (s, e) => { e.DrawDefault = true; };
            libraryView.ItemCheck += (s, e) => {
                if (libraryFilling) return;
                var entry = (SaveEntry)libraryView.Items[e.Index].Tag;
                if (GameRunningNow()) { e.NewValue = e.CurrentValue; return; }
                entry.InGame = e.NewValue == CheckState.Checked;
                if (!entry.InGame) entry.Next = false;
                entry.Write();
                // One per slot: the others of its slot leave the game.
                if (entry.InGame)
                    foreach (var other in LoadLibrary().Where(o => o.Id != entry.Id && o.Slot == entry.Slot && o.InGame)) { other.InGame = false; other.Next = false; other.Write(); }
                BeginInvoke(new Action(FillLibraryView));
            };
            card.Controls.Add(libraryView);
            cy += 190 + 12;
            Func<string, bool, Pill> pill = (text, main) => new Pill { Main = main, Text = text, Size = new Size(Kit.PillW(text, 9.25f, 140), 34) };
            var take = pill(L("Add the game's saves", "Adicionar os saves do jogo", "Ajouter les sauvegardes du jeu"), true);
            take.Click += (s, e) => {
                if (GameRunningNow()) return;
                var lib = LoadLibrary();
                int n = TakeInGameSaves(lib);
                FillLibraryView();
                Log(L("Save library: ", "Biblioteca de saves: ", "Bibliothèque : ") + n + L(" added.", " adicionado(s).", " ajoutée(s)."));
            };
            var next = pill(L("Use next game", "Usar no proximo jogo", "Prochaine partie"), false);
            next.Click += (s, e) => {
                var entry = PickedEntry(); if (entry == null || GameRunningNow()) return;
                foreach (var o in LoadLibrary()) { bool me = o.Id == entry.Id; if (o.Next != me || (me && !o.InGame) || (!me && o.Slot == entry.Slot && o.InGame)) { o.Next = me; if (me) o.InGame = true; else if (o.Slot == entry.Slot) o.InGame = false; o.Write(); } }
                FillLibraryView();
            };
            var rename = pill(L("Rename", "Mudar o nome", "Renommer"), false);
            rename.Click += (s, e) => {
                var entry = PickedEntry(); if (entry == null) return;
                var name = Microsoft.VisualBasic.Interaction.InputBox(L("A name for this save:", "Um nome para este save:", "Un nom pour cette sauvegarde :"), "Julia's Launcher", entry.Name);
                if (string.IsNullOrWhiteSpace(name)) return;
                entry.Name = name.Trim(); entry.Write(); FillLibraryView();
            };
            var copy = pill(L("Duplicate", "Duplicar", "Dupliquer"), false);
            copy.Click += (s, e) => {
                var entry = PickedEntry(); if (entry == null) return;
                AddToLibrary(entry.ContainerDir, entry.Name + L(" (copy)", " (copia)", " (copie)"), false);
                FillLibraryView();
            };
            var delete = pill(L("Delete", "Apagar", "Supprimer"), false);
            delete.Click += (s, e) => {
                var entry = PickedEntry(); if (entry == null || GameRunningNow()) return;
                if (MessageBox.Show(this, L("Delete \"", "Apagar \"", "Supprimer « ") + entry.Name + L("\" from the library? It goes to the backups folder first.", "\" da biblioteca? Vai primeiro para a pasta das copias.", " » de la bibliothèque ? Elle va d'abord dans le dossier des copies."),
                    "Julia's Launcher", MessageBoxButtons.YesNo, MessageBoxIcon.Question) != DialogResult.Yes) return;
                try
                {
                    Directory.CreateDirectory(SaveBackups);
                    ZipFile.CreateFromDirectory(entry.Dir, Path.Combine(SaveBackups, "deleted-" + entry.Id + ".zip"));
                    Directory.Delete(entry.Dir, true);
                }
                catch (Exception ex) { Log(ex.Message); }
                FillLibraryView();
            };
            var open = pill(L("Open folder", "Abrir pasta", "Ouvrir le dossier"), false);
            open.Click += (s, e) => { Directory.CreateDirectory(SaveLibraryDir); try { System.Diagnostics.Process.Start("explorer.exe", "\"" + SaveLibraryDir + "\""); } catch (Exception) { } };
            cy = Kit.Row(card, 20, cy, W - 40, take, next, rename, copy, delete, open) + 14;
            card.Height = cy;
            page.Controls.Add(card);
            FillLibraryView();
            return y + card.Height + 18;
        }
    }
}
