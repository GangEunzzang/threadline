"use client";

import { login } from "../../src/api/auth";

export default function Login() {
  return (
    <main>
      <h1>Sign in</h1>
      <button onClick={() => login("staff@example.com", "secret")}>Sign in</button>
    </main>
  );
}
