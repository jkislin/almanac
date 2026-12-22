---
name: best-practices
description: Enforce best practices in the codebase. Use when asked to check or correct adherence to coding best practices.
---

Whenever I ask an agent explicitly to apply best practices, or when I give it the keyword `bp!;` to start or end the prompt, it should follow the guidelines outlined below:

- Ensure that the code is efficient, maintainable, and follows the principles of clean code.
- Follow established design patterns and avoid anti-patterns.
- Prioritize readability and clarity in the code structure and naming conventions.
- Write modular and reusable code, avoiding duplication and promoting separation of concerns.
- Ensure proper error handling and input validation to maintain robustness and security.
- Write comprehensive tests to verify code correctness and prevent regressions.
- Continuously review and refactor code to improve quality and maintainability.

The agent should acknowledge that it read in `bp!;` (or that I told it in plain text to apply best practices) and explain that it's following this `SKILL.md` guideline.

The agent should follow human-generated documentation from language and framework maintainers to ensure adherence to recommended practices and guidelines, rather than rely on LLM-generated suggestions alone.