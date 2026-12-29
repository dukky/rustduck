mkdir -p data; ~/rustduck-data/vssh canada 'cd judge1229; tar czf - pos.txt out jud sig.txt' | tar xzf - -C data
