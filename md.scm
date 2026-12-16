;; md.hx: GitHub-style Markdown preview for Helix (Steel fork).
;;
;;   (require "md-hx/md.scm")
;;   (md-configure! #:port 7878)                        ; optional
;;   (keymap (global) (normal (space (m ":md-preview"))))
;;
;; :md-preview starts md-hx-server (once per Helix session) and shows the
;; current file in the browser. Saving a Markdown file re-renders it live.
;; Over SSH no browser is opened: the URL is shown, for an `ssh -L` tunnel.

(require "helix/editor.scm")
(require "helix/misc.scm")
(require-builtin steel/strings)

(provide md-configure!
         md-preview
         md-preview-browser
         md-preview-url
         md-preview-stop)

(define *server-path* "md-hx-server")
(define *port* 7878)
(define *host* "127.0.0.1")
(define *browser* #t)

;; The running server: (list child stdin-port url), or #f.
(define *server* #f)
(define *save-hook-registered?* #f)

;;@doc
;; Configure md.hx. All keywords are optional:
;;   #:server   path to the md-hx-server binary (default: found on PATH)
;;   #:port     first port to try (default 7878; the next free one is used if busy)
;;   #:host     address to bind (default 127.0.0.1)
;;   #:browser  #f never opens a browser, only shows the URL
(define (md-configure! #:server [server *server-path*]
                       #:port [port *port*]
                       #:host [host *host*]
                       #:browser [browser *browser*])
  (set! *server-path* server)
  (set! *port* port)
  (set! *host* host)
  (set! *browser* browser))

(define (env-set? name)
  (let ([r (maybe-get-env-var name)])
    (and (Ok? r) (not (equal? (Ok->value r) "")))))

(define (remote-session?)
  (or (env-set? "SSH_CONNECTION") (env-set? "SSH_TTY")))

(define (markdown-path? path)
  (and (string? path)
       (or (ends-with? path ".md")
           (ends-with? path ".markdown")
           (ends-with? path ".MD")
           (ends-with? path ".mdown")
           (ends-with? path ".mkd"))))

(define (current-path)
  (editor-document->path (editor->doc-id (editor-focus))))

(define (server-send! line)
  (let ([port (list-ref *server* 1)])
    (write-string (string-append line "\n") port)
    (flush-output-port port)))

(define (server-url)
  (and *server* (list-ref *server* 2)))

;; Starts the server unless it runs. Returns #t when it is up.
(define (ensure-server!)
  (or (and *server* #t)
      (let* ([args (append (list "--port" (number->string *port*) "--host" *host*)
                           (if *browser* '() (list "--no-browser")))]
             [proc (~> (command *server-path* args) with-stdin-piped with-stdout-piped spawn-process)])
        (if (not (Ok? proc))
            (begin
              (set-status! (string-append "md.hx: cannot start " *server-path*
                                          " (install it with `cargo install --path .` in the md.hx repo)"))
              #f)
            (let* ([child (Ok->value proc)]
                   ;; The one line the server prints: "listening <url>".
                   [line (read-line-from-port (child-stdout child))]
                   [url (if (and (string? line) (starts-with? line "listening "))
                            (trim (substring line 10 (string-length line)))
                            #f)])
              (if url
                  (begin
                    (set! *server* (list child (child-stdin child) url))
                    (register-save-hook!)
                    #t)
                  (begin
                    (kill child)
                    (set-status! "md.hx: md-hx-server did not start")
                    #f)))))))

(define (on-document-saved doc-id)
  (when *server*
    (let ([path (editor-document->path doc-id)])
      (when (markdown-path? path)
        (server-send! (string-append "reload " path)))))
  void)

(define (register-save-hook!)
  (unless *save-hook-registered?*
    (set! *save-hook-registered?* #t)
    (register-hook 'document-saved on-document-saved)))

(define (show-url!)
  (set-status!
   (if (remote-session?)
       (string-append "md.hx: " (server-url) "  (remote: ssh -L " (number->string *port*)
                      ":localhost:" (number->string *port*) " <host>, then open it locally)")
       (string-append "md.hx: preview at " (server-url)))))

(define (with-markdown-file action)
  (let ([path (current-path)])
    (cond
      [(not (markdown-path? path)) (set-status! "md.hx: not a Markdown file")]
      [(ensure-server!) (action path)])))

;;@doc
;; Preview the current Markdown file in the browser. The open preview tab
;; follows along; a browser is opened only when no tab is showing.
(define (md-preview)
  (with-markdown-file
   (lambda (path)
     (server-send! (string-append "open " path))
     (show-url!))))

;;@doc
;; Open the current Markdown file in a new browser tab, even if one is open.
(define (md-preview-browser)
  (with-markdown-file
   (lambda (path)
     (server-send! (string-append "browser " path))
     (show-url!))))

;;@doc
;; Show the preview server's URL.
(define (md-preview-url)
  (if *server*
      (show-url!)
      (set-status! "md.hx: no preview running (:md-preview starts one)")))

;;@doc
;; Stop the preview server.
(define (md-preview-stop)
  (when *server*
    (close-output-port (list-ref *server* 1))
    (wait (list-ref *server* 0))
    (set! *server* #f)
    (set-status! "md.hx: preview stopped")))
