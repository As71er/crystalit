# Crystalit

A desktop project focused on game scenarios to manage screenshots with direct integration with Steam. It includes support for non-platform-dependent games that may or may not have a way to manage this type of capture. Crystalit aims to reduce the manual effort of having to track each folder or organize them accordingly, and provides a way to have quicker access to images no matter the location in storage and give more meaning to these digital moments by adding useful features.

_It's currently been developed for Windows_

## Features

- Bundling game folders as `zip`.
- Built-in Windows native screenshot (for games that doesn't have a way).
- Support for user's own screenshot tools, just pick the folder and add it to a game.
- Support for Steam games: Avoids conflicts with Steam's own tool as Crystalit will find the game automatically thanks to Steam's file structure.

## What's next?

- UI integration for already established features with **egui**.
- Gallery view.
- Support for MarkDown annotations.
- Linux (Wayland) support.

---

### Side Note

As a personal project to learn Rust and a bit of the Windows API, I started this to create something thay I'd find useful (and it was a good excuse to learn more). I like taking photos in games, but sometimes It's a burden to navigate to each folder and interact with the images, even to make use of them in my MarkDown notes about a game. Ideally this will look like a gallery, so that's why there is an already coded part but not a particular integration as I tried to design for it already; for now I've left the groundwork as I learn more details or refactor the code.
