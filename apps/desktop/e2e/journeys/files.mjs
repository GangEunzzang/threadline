const SPEC = "Show the cart count in the header\nCustomers see how many items are in the cart.\n\n## Done when\n- The header shows the count";

async function openFiles(t) {
  await t.open(t.fixture());
  const f = await t.feature(SPEC);
  await t.goFeature(f.id);
  await t.tap(t.page.getByRole("button", { name: "Files", exact: true }));
  await t.see(t.page.getByRole("tree", { name: "Files" }));
  return f;
}

const row = (t, path) => t.page.getByRole("tree", { name: "Files" }).locator(`button[title="${path}"]`).first();

export default {
  "Open and edit a file": async (t) => {
    let f;
    await t.step("Open Files on a built feature", async () => {
      f = await openFiles(t);
      await t.see("Open a file from the list");
    });
    await t.step("Open src/cart.js from the tree", async () => {
      await t.tap(row(t, "src"));
      await t.tap(row(t, "src/cart.js"));
      await t.see(t.page.getByRole("textbox", { name: "Editor for src/cart.js" }));
      await t.see("export function total");
    });
    await t.step("Edit and save with ⌘S", async () => {
      const editor = t.page.getByRole("textbox", { name: "Editor for src/cart.js" });
      await editor.click();
      await t.page.keyboard.press("ControlOrMeta+End");
      await t.page.keyboard.type("\nexport const VERSION = 2;\n");
      await t.see("Not saved");
      await t.page.keyboard.press("ControlOrMeta+s");
      await t.see(t.page.getByText(/^Saved/));
      const file = await t.rpc("files.read", { repo: t.repo, id: f.id, path: "src/cart.js" });
      const text = JSON.stringify(file);
      if (!text.includes("VERSION = 2")) throw new Error("the saved file doesn't have the edit");
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.tap(t.page.getByRole("button", { name: "Files", exact: true }));
      await t.see(t.page.getByRole("tree", { name: "Files" }));
      await t.see("VERSION = 2");
    });
  },
  "Find a file by name": async (t) => {
    await t.step("Open Files on a built feature", async () => {
      await openFiles(t);
    });
    await t.step("Search for checkout", async () => {
      await t.tap(t.page.getByRole("button", { name: /Find a file/ }));
      const box = t.page.getByPlaceholder("Open a file");
      await box.fill("checkout");
      await t.see(t.page.getByRole("option").filter({ hasText: "checkout.md" }));
    });
    await t.step("Open the match", async () => {
      await t.page.keyboard.press("Enter");
      await t.see("How the cart total is worked out.");
    });
  },
  "Create and rename then delete and restore": async (t) => {
    await t.step("Open Files on a built feature", async () => {
      await openFiles(t);
    });
    await t.step("Create notes.md", async () => {
      await t.tap(t.page.getByRole("button", { name: "New file", exact: true }));
      const name = t.page.getByRole("textbox", { name: "File name" });
      await name.fill("notes.md");
      await name.press("Enter");
      await t.see(row(t, "notes.md"));
    });
    await t.step("Rename it to todo.md", async () => {
      await row(t, "notes.md").hover();
      await t.tap(t.page.getByRole("button", { name: "Rename notes.md" }));
      const name = t.page.getByRole("textbox", { name: "Rename notes.md" });
      await name.fill("todo.md");
      await name.press("Enter");
      await t.see(row(t, "todo.md"));
    });
    await t.step("Delete it and undo", async () => {
      await row(t, "todo.md").hover();
      await t.tap(t.page.getByRole("button", { name: "Delete todo.md" }));
      await t.see("Deleted todo.md.");
      await t.tap(t.page.getByRole("button", { name: "Undo", exact: true }));
      await t.see(row(t, "todo.md"));
    });
    await t.step("Delete again and restore from Recently deleted", async () => {
      await row(t, "todo.md").hover();
      await t.tap(t.page.getByRole("button", { name: "Delete todo.md" }));
      await t.until(async () => (await row(t, "todo.md").count()) === 0, { what: "todo.md to leave the tree" });
      await t.tap(t.page.getByText("Recently deleted"));
      await t.tap(t.page.getByRole("button", { name: "Restore todo.md" }));
      await t.see(row(t, "todo.md"));
    });
  },
};
