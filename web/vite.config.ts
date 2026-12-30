import { defineConfig } from "vite";
export default defineConfig({ base: "./", build: { target: "es2022" }, server: { proxy: { "/api": "http://127.0.0.1:4173" } }, test: { include: ["tests/**/*.test.ts"] } } as never);
