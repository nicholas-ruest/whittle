import tseslint from "typescript-eslint";
export default tseslint.config({ ignores: ["dist", "pkg", "e2e/screenshots.mjs"] }, ...tseslint.configs.recommended);
