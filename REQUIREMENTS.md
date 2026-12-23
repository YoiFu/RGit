# RGit – Tài liệu yêu cầu

Git client desktop gọn nhẹ (Tauri 2 + Rust + Svelte 5), lấy cảm hứng từ GitHub Desktop.

## Công nghệ
- Tauri 2 (Rust). Git engine hybrid: `git2` để đọc (status, log, graph, diff, blame); `git` CLI cho clone/fetch/pull/push/stash.
- Xác thực: dùng credential/SSH sẵn có của Git hệ thống.
- Frontend: Svelte 5 + TypeScript + Vite. i18n: English + Tiếng Việt.
- Nền tảng: Windows (chính), macOS.

## Chức năng
- F1 Repository: clone / init / add local, danh sách nhiều repo, quản lý remote.
- F2 Đồng bộ: fetch / pull / push, ahead/behind, auto-fetch, tự set upstream.
- F3 Changes: stage theo file và theo dòng/hunk, discard, commit (summary + description), amend, undo commit, stash, thêm vào .gitignore.
- F4 Diff: split / unified, ẩn whitespace, ảnh, binary.
- F5 Branch: tạo / chuyển / đổi tên / xóa (local + remote), tag. Tên branch: dấu cách -> `-`, chữ thường, giữ `/`.
- F6 History: dạng danh sách (kiểu GitHub Desktop) và dạng graph (đổi trong tab History), graph tất cả branch có bật/tắt, màu theo nhánh; lịch sử theo file, blame.
- F7 Search: commit ID, message, `author:`, branch/tag, `path:`, `since:` / `until:`.
- F8 Conflict: chỉ cảnh báo, liệt kê file, mở editor / đánh dấu resolved / abort.
- F9 Tiện ích: mở editor / terminal / Explorer, command palette (Ctrl/Cmd+K), phím tắt.
- F10 Theme: preset + theme editor, import/export JSON, theo hệ điều hành.

## Ngoài phạm vi
Merge, rebase, cherry-pick, revert, merge editor, GitHub API/PR, submodule, LFS, GPG, Linux.

## Lộ trình
- M1: scaffold, F1, F2, F3 (theo file), F4, theme preset, i18n
- M2: F5, F6 danh sách, F7
- M3: graph màu, stage theo dòng/hunk, stash, blame, F8
- M4: theme editor, F9, đóng gói
