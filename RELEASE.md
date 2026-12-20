Three things the other engines had and PostyFrames did not.

- **3D bodies.** `<solid shape="box" spin="6s"/>` is a real 3D body that turns, lit from the top left: box, ball, cylinder, cone, pyramid, prism, gem. Set its size, sides, tilt and colours, or drive the angles with formulas (`rx="360*ramp(t, 0.3, 2)"` flips a coin). No browser and no graphics card: eight turning bodies render 6 seconds of film in under a second.
- **A web player.** `postyframes embed film.html -o folder` writes the video, a poster and a small player page (play, scrub, repeat, sound, full screen, keyboard), and prints the `<iframe>` line for your site.
- **More of Lottie.** Packed `.lottie` files play, and pictures inside a Lottie file are drawn.
