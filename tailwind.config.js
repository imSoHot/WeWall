export default {
  content: ["./index.html", "./src/**/*.{ts,tsx}"],
  // 明暗主题由 <html> 上的 .dark 类驱动，状态由 useTheme 统一维护
  darkMode: "class",
  theme: {
    extend: {
      fontFamily: {
        sans: ['"Microsoft YaHei UI"', '"Segoe UI"', "system-ui", "sans-serif"],
      },
    },
  },
  plugins: [],
};
