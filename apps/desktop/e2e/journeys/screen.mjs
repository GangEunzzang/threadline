import { richShop } from "../lib/rich.mjs";

export default {
  "A screen collects everything about it": async (t) => {
    await t.step("Northwind with features at every stage", async () => {
      await richShop(t);
      await t.nav("Designs");
      await t.see(t.page.getByRole("heading", { name: "Checkout", exact: true }), 15_000);
    });
    await t.step("Open the Checkout screen", async () => {
      await t.tap(t.page.getByRole("region", { name: "Checkout" }).getByRole("button", { name: "Open screen" }));
      await t.see(t.page.getByRole("heading", { name: "Checkout", level: 1 }));
      await t.see(t.page.getByText("Passing").first());
    });
    await t.step("Now, design history, features, journeys, decisions and docs", async () => {
      await t.see(t.page.getByRole("region", { name: "Design history" }).getByText("v1"));
      const features = t.page.getByRole("region", { name: "Features that changed it" });
      await t.see(features.getByText("Pick a delivery slot at checkout"));
      await t.see(features.getByText("Save cards for faster checkout"));
      await t.see(t.page.getByRole("region", { name: "Journeys" }).getByText("Pay with a card"));
      await t.see(t.page.getByRole("region", { name: "Decisions" }).getByText("Slots are held for 15 minutes once picked"));
      await t.see(t.page.getByRole("region", { name: "Docs" }).getByText("Checkout screens"));
    });
    await t.step("Move to another screen from the tree", async () => {
      await t.tap(t.page.getByRole("navigation", { name: "Areas and screens" }).getByRole("button", { name: /^Cart/ }));
      await t.see(t.page.getByRole("heading", { name: "Cart", level: 1 }));
      await t.see(t.page.getByRole("region", { name: "Features that changed it" }).getByText("Apply coupon codes in the cart"));
    });
    await t.step("From a spec to its screen", async () => {
      await t.tap(t.page.getByRole("region", { name: "Features that changed it" }).getByText("Apply coupon codes in the cart"));
      await t.tap(t.page.getByRole("tab", { name: /Spec/ }));
      await t.tap(t.page.getByRole("complementary", { name: "About this spec" }).getByRole("button", { name: /Checkout/ }));
      await t.see(t.page.getByRole("heading", { name: "Checkout", level: 1 }));
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.see(t.page.getByRole("heading", { name: "Checkout", level: 1 }));
    });
  },
};
