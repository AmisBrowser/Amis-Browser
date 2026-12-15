# Gecko local patch manifest

Amis adds one untracked in-tree directory, `amis/`, to the Gecko
checkout. This manifest records every local file so a release can be
reproduced and audited against a clean Gecko tree.

- Gecko revision: `436fceea3a08ff3289126235ab272ab635d781b0`
- In-tree location: `F:\gecko\firefox\amis`
- Tracked copy: `gecko-app/amis/`
- Local diff: `amis/` is fully untracked (`git status` shows `?? amis/`);
  no tracked Gecko files are modified.

| File | Bytes | SHA-256 |
|---|---:|---|
| `app/amis.exe.manifest` | 1686 | `39edb0a946e64d747055d887242310e45cf5c1b0f517dd77b7cb05b370066888` |
| `app/amis.rc` | 401 | `9c407eb6582968206895244ddc064c1ac683d94d4e44f2280e5f96a67cf0859a` |
| `app/AmisApp.cpp` | 3555 | `fac4a899cb099f6bfdc7d053d295d487c6a59ec7688c308c7a91ead1d15f04b3` |
| `app/moz.build` | 1084 | `679b6b98ee3b7c3577fc464a31ed5a59031aae59d535dcc5a0c1637bd96eee03` |
| `app/profile/amis-prefs.js` | 6272 | `971bd11cb9b0c0f39ac3b44fb88e84e1bdd9b8f4d695a36b49baecfde132690d` |
| `app.mozbuild` | 410 | `bac00d73227aa58386d44e165f6f58caff1a2afe1e993332524fa86a0aab2a09` |
| `branding/amis.ico` | 54551 | `f035aabfe92b1f59b97fdcfd350c7e5429c40c95258e8a228ea6c8e65909a5aa` |
| `branding/configure.sh` | 235 | `aba708609e5ca61093dcd5f170929cf16e3af3d24837b36b5c93ba3281f388db` |
| `branding/icons/amis-128.png` | 19180 | `0c9e6295248ecab5b571880c40786648648cee4b85e6f3016d7863d911b6b2c5` |
| `branding/icons/amis-16.png` | 846 | `a919cec61bb7a6d784ed01c199bd53e0412fbbb861b9ac4563e856845fe55232` |
| `branding/icons/amis-256.png` | 41191 | `66c6461ef8384f22a3bf362e5531f3409e9aa419a0a2dcf343870b06c4760dac` |
| `branding/icons/amis-32.png` | 2329 | `fd170d3ec17e6abccde66c9d9207eeb47111df3150464c0a82f8de975e18cf8b` |
| `branding/icons/amis-48.png` | 4183 | `88afda5eacc25486d87a280e74863ed7ab2b2ad717917d3d900c4aa393900f0c` |
| `branding/icons/amis-512.png` | 102253 | `414d86bc039c5fc5acb0bfd73aa9498249483e1af8f0ce5e7de66a69a0fdb056` |
| `branding/icons/amis-64.png` | 6542 | `33e3ed6fd654e774090dc96f18f643992c114268746519a5d0d212b3c631dc33` |
| `branding/moz.build` | 303 | `11ca17bc58e4b2665d4eb6904999aa2bf97a8154456885132bdb6754d0584e50` |
| `chrome/amis-content.js` | 1140 | `c26ab7736f8aa7a065ab10956e45afdcc826860186cdb9a7489e718569b070e6` |
| `chrome/amis.css` | 5091 | `1ee5b8ddfe83213255d6b6090c5d02a4eb2c36920a26e2d58fc0838385a70b71` |
| `chrome/amis.js` | 23105 | `3e2bddda1c1c0b35342b010378ee2a39654cb2c0610e4d1f6bf9387cec7093a5` |
| `chrome/browser.xhtml` | 1904 | `84edc40e74654588708303ea3c131cb5bd442d353c30348ed1345ec001f7151a` |
| `chrome/jar.mn` | 441 | `8775f35c47b6e8f9dd242a319f0e576777cd086b31062eaa28dc15bdf744bca0` |
| `chrome/moz.build` | 317 | `32bd6ac905b6feae072ef8d49d4a5692d01d53b619f4c8a6e8e0c30fd6f0d066` |
| `chrome/store.html` | 16858 | `5a38fdf8eb2b8cfc7d1bbe5bd45b5dde8b647b921050dfd500e58c4621fc4896` |
| `chrome/store.js` | 28646 | `72a68fae5b1ca00e51e601170aa82bfa0ad6b02cced45fa4ed7f715b5b89c824` |
| `components/AmisContentHandler.sys.mjs` | 927 | `f07d2d7355c17add28a2e9410d968950c7b077450d3d0edbd1f001af1e22274b` |
| `components/components.conf` | 678 | `bde2d46e9bd5f2fbb901bd0c18e76eb6bbe52abfbbf283a7c51e5ded8f65b288` |
| `components/moz.build` | 387 | `b23d63d73fdc1f9178c38cf7c67fabc630862d4d4c9138af2e2a8044caae62a8` |
| `confvars.sh` | 208 | `e09f9396e899b8abf9942a596ad3a58ffd16e4e8cfdf1a701652f75dbfe6b97b` |
| `moz.build` | 484 | `daab0f3b87fbb7fec2ac40532630f6f54dad983fd912dc8b7182af41c9c68208` |
| `moz.configure` | 692 | `4900b70c623e401f6a2d7c06202902e7ad7c159c5b0f54fac58ba1b643c2c616` |

Total files: 30.
