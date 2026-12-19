// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

/** The one function of the package `qrcode-terminal` that this example uses. The package has no types of its own. */
declare module 'qrcode-terminal' {
  const qrcode: {
    /** Draws `text` as a QR code made of characters and gives it to `done`. `small` halves its height. */
    generate(text: string, options: { small?: boolean }, done: (picture: string) => void): void;
  };
  export default qrcode;
}
