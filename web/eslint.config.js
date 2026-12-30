import tseslint from "typescript-eslint";
export default tseslint.config({ ignores: ["dist", "pkg"] }, ...tseslint.configs.recommended);
