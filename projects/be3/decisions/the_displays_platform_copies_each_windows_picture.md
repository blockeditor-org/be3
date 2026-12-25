# The displays' platform copies each window's picture

Under the login session, the program's renderer draws each window into a picture it keeps, and
hands the platform that picture with where it changed (`Surface::Pictured`,
`beui_platform_drm::Pictures`). beui-platform-drm copies it into the image each display flips to
next, and draws the pointer over it. A display showing the window turned, or a mirror of another
resolution, shows a turned or scaled copy.

## Why

- A mirror shows the same window: the picture is drawn once, however many displays show it.
- The pointer moves without the program: a display redraws it over the picture it already has,
  which also erases it from where it was.
- Displays flip apart, each at its own refresh rate, and each of its images is as old as the
  frames since it was last shown. One whole picture per window serves all of them, with no
  damage kept per image.
- It costs no copy more than before: a renderer composites into a picture it keeps whichever way
  the result is shown.

## Rejected

- Handing the program each display's next image to draw into, as a swapchain does: it would draw
  a mirrored window once per display, and again for each move of the pointer. A mirror's image
  has another size than the window, so its picture would be laid out anew or scaled there anyway.
